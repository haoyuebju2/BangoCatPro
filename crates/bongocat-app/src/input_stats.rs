//! Local daily keyboard and mouse input statistics with atomic persistence.
//!
//! Only aggregate counts per local calendar date and per physical HID usage /
//! mouse button are stored. Keystroke sequences, timing intervals, and typed
//! text are never recorded.

use bongocat_input::MouseButton;
use bongocat_platform::local_calendar_date_and_hour;
use bongocat_runtime::{StatsControl, StatsEvent, StatsSubscription};
use bongocat_storage::{create_private_dir_all, write_private_atomic};
use bongocat_ui_protocol::{
    SettingsDailyInputStats, SettingsHourlyInputStats, SettingsInputStatsSnapshot,
    SettingsMouseButtonCounts,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub const INPUT_STATS_FILE_NAME: &str = "input-stats.json";
const INPUT_STATS_SCHEMA_VERSION: u32 = 1;
const FLUSH_INTERVAL: Duration = Duration::from_secs(5);
const IDLE_PARK_INTERVAL: Duration = Duration::from_secs(60);
const KPS_WINDOW: Duration = Duration::from_secs(1);
const CPM_WINDOW: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
struct PersistedMouseButtons {
    #[serde(default)]
    left: u64,
    #[serde(default)]
    right: u64,
    #[serde(default)]
    middle: u64,
    #[serde(default)]
    back: u64,
    #[serde(default)]
    forward: u64,
    #[serde(default)]
    other: u64,
}

impl From<PersistedMouseButtons> for SettingsMouseButtonCounts {
    fn from(value: PersistedMouseButtons) -> Self {
        Self {
            left: value.left,
            right: value.right,
            middle: value.middle,
            back: value.back,
            forward: value.forward,
            other: value.other,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
struct PersistedHourlyStats {
    #[serde(default)]
    keyboard_total: u64,
    #[serde(default)]
    mouse_total: u64,
    #[serde(default)]
    keys: BTreeMap<u16, u64>,
    #[serde(default)]
    mouse_buttons: PersistedMouseButtons,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
struct PersistedDailyStats {
    #[serde(default)]
    keyboard_total: u64,
    #[serde(default)]
    mouse_total: u64,
    #[serde(default)]
    keys: BTreeMap<u16, u64>,
    #[serde(default)]
    mouse_buttons: PersistedMouseButtons,
    #[serde(default)]
    peak_kps: u32,
    #[serde(default)]
    hours: BTreeMap<u8, PersistedHourlyStats>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct PersistedInputStats {
    schema_version: u32,
    #[serde(default)]
    days: BTreeMap<String, PersistedDailyStats>,
}

impl Default for PersistedInputStats {
    fn default() -> Self {
        Self {
            schema_version: INPUT_STATS_SCHEMA_VERSION,
            days: BTreeMap::new(),
        }
    }
}

struct SharedState {
    document: PersistedInputStats,
    recent_key_times: VecDeque<Instant>,
    dirty: bool,
    last_flush: Instant,
}

impl SharedState {
    fn new(document: PersistedInputStats) -> Self {
        Self {
            document,
            recent_key_times: VecDeque::new(),
            dirty: false,
            last_flush: Instant::now(),
        }
    }

    fn apply_events(&mut self, events: &[StatsEvent], date: &str, hour: u8) {
        self.apply_events_at(events, date, hour, Instant::now());
    }

    fn apply_events_at(&mut self, events: &[StatsEvent], date: &str, hour: u8, now: Instant) {
        if events.is_empty() {
            return;
        }
        let hour = hour.min(23);
        let latest_at = events
            .iter()
            .map(|event| event.at.value())
            .max()
            .unwrap_or(0);
        let day = self.document.days.entry(date.to_owned()).or_default();
        for event in events {
            match event.control {
                StatsControl::Key(usage) => {
                    day.keyboard_total = day.keyboard_total.saturating_add(1);
                    let entry = day.keys.entry(usage).or_insert(0);
                    *entry = entry.saturating_add(1);

                    let hour_bucket = day.hours.entry(hour).or_default();
                    hour_bucket.keyboard_total = hour_bucket.keyboard_total.saturating_add(1);
                    let hour_entry = hour_bucket.keys.entry(usage).or_insert(0);
                    *hour_entry = hour_entry.saturating_add(1);

                    let delta_ms = latest_at.saturating_sub(event.at.value());
                    let event_instant = now
                        .checked_sub(Duration::from_millis(delta_ms))
                        .unwrap_or(now);
                    self.recent_key_times.push_back(event_instant);
                    prune_old_key_times(&mut self.recent_key_times, now);
                    let kps_now =
                        count_within_window(&self.recent_key_times, event_instant, KPS_WINDOW);
                    day.peak_kps = day.peak_kps.max(kps_now);
                }
                StatsControl::Mouse(button) => {
                    day.mouse_total = day.mouse_total.saturating_add(1);
                    increment_mouse_button(&mut day.mouse_buttons, button);

                    let hour_bucket = day.hours.entry(hour).or_default();
                    hour_bucket.mouse_total = hour_bucket.mouse_total.saturating_add(1);
                    increment_mouse_button(&mut hour_bucket.mouse_buttons, button);
                }
            }
        }
        self.dirty = true;
    }

    fn snapshot(&mut self, today: String, current_hour: u8) -> SettingsInputStatsSnapshot {
        self.snapshot_at(today, current_hour, Instant::now())
    }

    fn snapshot_at(
        &mut self,
        today: String,
        current_hour: u8,
        now: Instant,
    ) -> SettingsInputStatsSnapshot {
        prune_old_key_times(&mut self.recent_key_times, now);
        let current_kps = count_within_window(&self.recent_key_times, now, KPS_WINDOW);
        let current_cpm = self.recent_key_times.len() as u32;

        let mut days = Vec::with_capacity(self.document.days.len());
        let mut lifetime_keyboard_total = 0_u64;
        let mut lifetime_mouse_total = 0_u64;
        let mut lifetime_keys = BTreeMap::<u16, u64>::new();
        let mut lifetime_mouse_buttons = SettingsMouseButtonCounts::default();
        let mut lifetime_peak_kps = 0_u32;

        for (date, bucket) in &self.document.days {
            let mouse_buttons = SettingsMouseButtonCounts::from(bucket.mouse_buttons);
            lifetime_keyboard_total = lifetime_keyboard_total.saturating_add(bucket.keyboard_total);
            lifetime_mouse_total = lifetime_mouse_total.saturating_add(bucket.mouse_total);
            lifetime_mouse_buttons.add_assign(mouse_buttons);
            lifetime_peak_kps = lifetime_peak_kps.max(bucket.peak_kps);
            for (&usage, &count) in &bucket.keys {
                let total = lifetime_keys.entry(usage).or_insert(0);
                *total = total.saturating_add(count);
            }
            let hours = bucket
                .hours
                .iter()
                .filter(|&(&hour, _)| hour <= 23)
                .map(|(&hour, h)| {
                    (
                        hour,
                        SettingsHourlyInputStats {
                            keyboard_total: h.keyboard_total,
                            mouse_total: h.mouse_total,
                            keys: h.keys.clone(),
                            mouse_buttons: SettingsMouseButtonCounts::from(h.mouse_buttons),
                        },
                    )
                })
                .collect();
            days.push(SettingsDailyInputStats {
                date: date.clone(),
                keyboard_total: bucket.keyboard_total,
                mouse_total: bucket.mouse_total,
                keys: bucket.keys.clone(),
                mouse_buttons,
                peak_kps: bucket.peak_kps,
                hours,
            });
        }

        let today_peak_kps = self
            .document
            .days
            .get(&today)
            .map_or(0, |bucket| bucket.peak_kps)
            .max(current_kps);
        lifetime_peak_kps = lifetime_peak_kps.max(today_peak_kps);

        SettingsInputStatsSnapshot {
            today,
            current_hour: current_hour.min(23),
            days,
            lifetime_keyboard_total,
            lifetime_mouse_total,
            lifetime_keys,
            lifetime_mouse_buttons,
            current_kps,
            current_cpm,
            today_peak_kps,
            lifetime_peak_kps,
        }
    }
}

fn increment_mouse_button(buttons: &mut PersistedMouseButtons, button: MouseButton) {
    let counter = match button {
        MouseButton::Left => &mut buttons.left,
        MouseButton::Right => &mut buttons.right,
        MouseButton::Middle => &mut buttons.middle,
        MouseButton::Back => &mut buttons.back,
        MouseButton::Forward => &mut buttons.forward,
        MouseButton::Other(_) => &mut buttons.other,
    };
    *counter = counter.saturating_add(1);
}

fn prune_old_key_times(recent: &mut VecDeque<Instant>, now: Instant) {
    while let Some(&front) = recent.front() {
        if now.saturating_duration_since(front) >= CPM_WINDOW {
            recent.pop_front();
        } else {
            break;
        }
    }
}

fn count_within_window(recent: &VecDeque<Instant>, anchor: Instant, window: Duration) -> u32 {
    recent
        .iter()
        .rev()
        .filter(|&&ts| ts <= anchor && anchor.saturating_duration_since(ts) < window)
        .count() as u32
}

pub(crate) struct InputStatsService {
    path: PathBuf,
    subscription: StatsSubscription,
    shared: Arc<Mutex<SharedState>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl InputStatsService {
    pub(crate) fn start(path: PathBuf, subscription: StatsSubscription) -> Self {
        let initial = load_or_default(&path);
        let shared = Arc::new(Mutex::new(SharedState::new(initial)));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_path = path.clone();
        let worker_subscription = subscription.clone();
        let worker_shared = Arc::clone(&shared);
        let worker_stop = Arc::clone(&stop);

        let worker = thread::Builder::new()
            .name("bongocat-input-stats".into())
            .spawn(move || {
                worker_subscription.set_waker(thread::current());
                run_worker(
                    &worker_path,
                    &worker_subscription,
                    &worker_shared,
                    &worker_stop,
                );
            })
            .ok();

        Self {
            path,
            subscription,
            shared,
            stop,
            worker,
        }
    }

    pub(crate) fn snapshot(&self) -> SettingsInputStatsSnapshot {
        let now = local_calendar_date_and_hour();
        let today = now.date.format_ymd();
        let (events, _) = self.subscription.drain();
        let mut guard = self
            .shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.apply_events(&events, &today, now.hour);
        guard.snapshot(today, now.hour)
    }

    pub(crate) fn reset(&self) -> SettingsInputStatsSnapshot {
        let now = local_calendar_date_and_hour();
        let today = now.date.format_ymd();
        let _ = self.subscription.drain();
        let payload = {
            let mut guard = self
                .shared
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.document = PersistedInputStats::default();
            guard.recent_key_times.clear();
            guard.dirty = false;
            guard.last_flush = Instant::now();
            guard.document.clone()
        };
        let _ = persist_document(&self.path, &payload);
        SettingsInputStatsSnapshot {
            today,
            current_hour: now.hour,
            ..SettingsInputStatsSnapshot::default()
        }
    }

    pub(crate) fn shutdown(mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker.thread().unpark();
            let _ = worker.join();
        } else {
            flush_now(&self.path, &self.subscription, &self.shared);
        }
    }
}

fn run_worker(
    path: &Path,
    subscription: &StatsSubscription,
    shared: &Mutex<SharedState>,
    stop: &AtomicBool,
) {
    loop {
        let (events, _) = subscription.drain();
        let should_flush_document = {
            let mut guard = shared
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if !events.is_empty() {
                let now = local_calendar_date_and_hour();
                let today = now.date.format_ymd();
                guard.apply_events(&events, &today, now.hour);
            }
            let stopping = stop.load(Ordering::Acquire);
            if guard.dirty && (stopping || guard.last_flush.elapsed() >= FLUSH_INTERVAL) {
                guard.dirty = false;
                guard.last_flush = Instant::now();
                Some(guard.document.clone())
            } else {
                None
            }
        };

        if let Some(document) = should_flush_document {
            let _ = persist_document(path, &document);
        }

        if stop.load(Ordering::Acquire) {
            break;
        }

        let wait = {
            let guard = shared
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.dirty {
                FLUSH_INTERVAL.saturating_sub(guard.last_flush.elapsed())
            } else {
                IDLE_PARK_INTERVAL
            }
        };
        if !wait.is_zero() {
            thread::park_timeout(wait);
        }
    }
}

fn flush_now(path: &Path, subscription: &StatsSubscription, shared: &Mutex<SharedState>) {
    let (events, _) = subscription.drain();
    let document = {
        let mut guard = shared
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !events.is_empty() {
            let now = local_calendar_date_and_hour();
            let today = now.date.format_ymd();
            guard.apply_events(&events, &today, now.hour);
        }
        if guard.dirty {
            guard.dirty = false;
            guard.last_flush = Instant::now();
            Some(guard.document.clone())
        } else {
            None
        }
    };
    if let Some(document) = document {
        let _ = persist_document(path, &document);
    }
}

fn load_or_default(path: &Path) -> PersistedInputStats {
    let Ok(bytes) = fs::read(path) else {
        return PersistedInputStats::default();
    };
    match serde_json::from_slice::<PersistedInputStats>(&bytes) {
        Ok(document) if document.schema_version == INPUT_STATS_SCHEMA_VERSION => document,
        _ => PersistedInputStats::default(),
    }
}

fn persist_document(path: &Path, document: &PersistedInputStats) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent() {
        create_private_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(document)
        .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
    write_private_atomic(path, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bongocat_runtime::{
        InputControl, InputEdge, InputEvent, InputSource, MonotonicMillis, PhysicalKey,
        RuntimeOwner,
    };
    use tempfile::tempdir;

    #[test]
    fn shared_state_aggregates_per_day_and_lifetime_counts() {
        let mut state = SharedState::new(PersistedInputStats::default());
        state.apply_events(
            &[
                StatsEvent {
                    control: StatsControl::Key(0x04),
                    modifiers: bongocat_input::PressedModifiers::NONE,
                    at: MonotonicMillis::new(1),
                },
                StatsEvent {
                    control: StatsControl::Key(0x04),
                    modifiers: bongocat_input::PressedModifiers::NONE,
                    at: MonotonicMillis::new(2),
                },
                StatsEvent {
                    control: StatsControl::Mouse(MouseButton::Left),
                    modifiers: bongocat_input::PressedModifiers::NONE,
                    at: MonotonicMillis::new(3),
                },
            ],
            "2026-12-06",
            22,
        );
        state.apply_events(
            &[
                StatsEvent {
                    control: StatsControl::Key(0x2c),
                    modifiers: bongocat_input::PressedModifiers::NONE,
                    at: MonotonicMillis::new(4),
                },
                StatsEvent {
                    control: StatsControl::Mouse(MouseButton::Right),
                    modifiers: bongocat_input::PressedModifiers::NONE,
                    at: MonotonicMillis::new(5),
                },
            ],
            "2026-12-07",
            8,
        );

        let snap = state.snapshot("2026-12-07".to_owned(), 8);
        assert_eq!(snap.current_hour, 8);
        assert_eq!(snap.days.len(), 2);
        assert_eq!(
            snap.days[0].hours.get(&22).map(|h| h.keyboard_total),
            Some(2)
        );
        assert_eq!(snap.days[0].hours.get(&22).map(|h| h.mouse_total), Some(1));
        assert_eq!(
            snap.days[1].hours.get(&8).map(|h| h.keyboard_total),
            Some(1)
        );
        assert_eq!(snap.days[1].hours.get(&8).map(|h| h.mouse_total), Some(1));
        assert_eq!(snap.lifetime_keyboard_total, 3);
        assert_eq!(snap.lifetime_mouse_total, 2);
        assert_eq!(snap.lifetime_keys.get(&0x04), Some(&2));
        assert_eq!(snap.lifetime_keys.get(&0x2c), Some(&1));
        assert_eq!(snap.lifetime_mouse_buttons.left, 1);
        assert_eq!(snap.lifetime_mouse_buttons.right, 1);
    }

    #[test]
    fn legacy_stats_file_without_hours_deserializes_cleanly() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join(INPUT_STATS_FILE_NAME);
        fs::write(
            &path,
            r#"{"schema_version":1,"days":{"2026-12-06":{"keyboard_total":12,"mouse_total":4}}}"#,
        )
        .expect("write legacy");
        let loaded = load_or_default(&path);
        let day = loaded.days.get("2026-12-06").expect("day");
        assert_eq!(day.keyboard_total, 12);
        assert_eq!(day.mouse_total, 4);
        assert!(day.hours.is_empty());
    }

    #[test]
    fn service_persists_runtime_presses_filters_repeats_and_reloads() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join(INPUT_STATS_FILE_NAME);
        let runtime = RuntimeOwner::start(true, 64);
        let service = InputStatsService::start(path.clone(), runtime.client().subscribe_stats());
        let producer = runtime.input_producer();

        producer
            .publish(InputEvent::Edge {
                control: InputControl::Key(PhysicalKey::KEY_A),
                edge: InputEdge::Down,
                source: InputSource::Capture,
                at: MonotonicMillis::new(1),
            })
            .expect("down");
        // Key repeat while still held must not increment counts again.
        producer
            .publish(InputEvent::Edge {
                control: InputControl::Key(PhysicalKey::KEY_A),
                edge: InputEdge::Down,
                source: InputSource::Capture,
                at: MonotonicMillis::new(2),
            })
            .expect("repeat");
        producer
            .publish(InputEvent::Edge {
                control: InputControl::Key(PhysicalKey::KEY_A),
                edge: InputEdge::Up,
                source: InputSource::Capture,
                at: MonotonicMillis::new(3),
            })
            .expect("up");
        producer
            .publish(InputEvent::Edge {
                control: InputControl::Mouse(MouseButton::Left),
                edge: InputEdge::Down,
                source: InputSource::Capture,
                at: MonotonicMillis::new(4),
            })
            .expect("mouse down");

        let _ = runtime.shutdown(Duration::from_secs(2));
        let snap = service.snapshot();
        assert_eq!(snap.lifetime_keyboard_total, 1);
        assert_eq!(snap.lifetime_mouse_total, 1);
        assert_eq!(snap.lifetime_keys.get(&0x04), Some(&1));
        assert_eq!(snap.lifetime_mouse_buttons.left, 1);

        service.shutdown();

        let reloaded = load_or_default(&path);
        assert_eq!(reloaded.schema_version, INPUT_STATS_SCHEMA_VERSION);
        assert_eq!(reloaded.days.len(), 1);
        let day = reloaded.days.values().next().expect("persisted day");
        assert_eq!(day.keyboard_total, 1);
        assert_eq!(day.mouse_total, 1);
        assert_eq!(day.keys.get(&0x04), Some(&1));
        assert_eq!(day.mouse_buttons.left, 1);
    }

    #[test]
    fn typing_speed_tracks_kps_cpm_and_peaks_across_windows() {
        let mut state = SharedState::new(PersistedInputStats::default());
        let t0 = Instant::now();
        let burst = [
            StatsEvent {
                control: StatsControl::Key(0x04),
                modifiers: bongocat_input::PressedModifiers::NONE,
                at: MonotonicMillis::new(100),
            },
            StatsEvent {
                control: StatsControl::Key(0x05),
                modifiers: bongocat_input::PressedModifiers::NONE,
                at: MonotonicMillis::new(200),
            },
            StatsEvent {
                control: StatsControl::Key(0x06),
                modifiers: bongocat_input::PressedModifiers::NONE,
                at: MonotonicMillis::new(300),
            },
        ];
        state.apply_events_at(&burst, "2026-12-08", 10, t0 + Duration::from_millis(300));
        let snap_now =
            state.snapshot_at("2026-12-08".to_owned(), 10, t0 + Duration::from_millis(350));
        assert_eq!(snap_now.current_kps, 3);
        assert_eq!(snap_now.current_cpm, 3);
        assert_eq!(snap_now.today_peak_kps, 3);
        assert_eq!(snap_now.lifetime_peak_kps, 3);

        // After 2 seconds, KPS decays to 0 while CPM and peak remain 3.
        let snap_2s = state.snapshot_at("2026-12-08".to_owned(), 10, t0 + Duration::from_secs(2));
        assert_eq!(snap_2s.current_kps, 0);
        assert_eq!(snap_2s.current_cpm, 3);
        assert_eq!(snap_2s.today_peak_kps, 3);

        // After 61 seconds, CPM also decays to 0 while peak persists.
        let snap_61s = state.snapshot_at("2026-12-08".to_owned(), 10, t0 + Duration::from_secs(61));
        assert_eq!(snap_61s.current_kps, 0);
        assert_eq!(snap_61s.current_cpm, 0);
        assert_eq!(snap_61s.today_peak_kps, 3);
        assert_eq!(snap_61s.lifetime_peak_kps, 3);
    }
}
