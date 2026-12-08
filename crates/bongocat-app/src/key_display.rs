//! Background service that renders live keyboard presses as a right-side
//! comic speech bubble on the overlay HUD.

use bongocat_config::KeyDisplayStyle;
use bongocat_input::{ModifierKey, PressedModifiers};
use bongocat_plugin_hud::{
    HudConsumer, HudLayer, HudProducer, HudViewport, HudViewportReader, KeyBubbleRenderer,
    KeyBubbleStyle, combine_hud_layers, latest_hud_channel, load_platform_font,
};
use bongocat_runtime::{StatsControl, StatsEvent, StatsSubscription};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    thread::{self, JoinHandle, Thread},
    time::{Duration, Instant},
};

const MAX_HISTORY_ENTRIES: usize = 5;
const HOLD_DURATION: Duration = Duration::from_millis(1500);
const FADE_DURATION: Duration = Duration::from_millis(350);
const FADE_TICK: Duration = Duration::from_millis(33);
const ACTIVE_POLL_INTERVAL: Duration = Duration::from_millis(100);
const KPS_WINDOW: Duration = Duration::from_secs(1);
const CPM_WINDOW: Duration = Duration::from_secs(60);
const SPEED_DECAY_TICK: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, PartialEq, Eq)]
struct BubbleEntry {
    current_label: String,
    history_label: String,
    modifier_only: bool,
    modifiers: PressedModifiers,
}

#[derive(Default)]
struct KeyDisplayState {
    entries: VecDeque<BubbleEntry>,
    last_event_at: Option<Instant>,
    recent_key_times: VecDeque<Instant>,
    peak_kps: u32,
}

impl KeyDisplayState {
    fn clear_bubble(&mut self) {
        self.entries.clear();
        self.last_event_at = None;
    }

    fn record_speed(&mut self, now: Instant) {
        self.recent_key_times.push_back(now);
        self.prune_speed(now);
        let kps = self.current_kps(now);
        self.peak_kps = self.peak_kps.max(kps);
    }

    fn prune_speed(&mut self, now: Instant) {
        while let Some(&front) = self.recent_key_times.front() {
            if now.saturating_duration_since(front) >= CPM_WINDOW {
                self.recent_key_times.pop_front();
            } else {
                break;
            }
        }
    }

    fn current_kps(&self, now: Instant) -> u32 {
        self.recent_key_times
            .iter()
            .rev()
            .take_while(|&&ts| now.saturating_duration_since(ts) < KPS_WINDOW)
            .count() as u32
    }

    fn current_cpm(&self) -> u32 {
        self.recent_key_times.len() as u32
    }

    fn next_speed_wakeup(&self, now: Instant) -> Option<Duration> {
        let oldest = self.recent_key_times.front().copied()?;
        let newest = self.recent_key_times.back().copied()?;
        if now.saturating_duration_since(newest) < KPS_WINDOW {
            Some(SPEED_DECAY_TICK)
        } else {
            let until_cpm_drop = CPM_WINDOW.saturating_sub(now.saturating_duration_since(oldest));
            Some(
                until_cpm_drop
                    .max(Duration::from_millis(50))
                    .min(Duration::from_secs(1)),
            )
        }
    }

    fn record_key(&mut self, usage: u16, modifiers: PressedModifiers, now: Instant) -> bool {
        let Some(entry) = build_bubble_entry(usage, modifiers) else {
            return false;
        };
        let replace_trailing = self.entries.back().is_some_and(|prev| {
            prev.modifier_only && modifiers_contains_all(modifiers, prev.modifiers)
        });
        if replace_trailing {
            self.entries.pop_back();
        }
        if self.entries.len() == MAX_HISTORY_ENTRIES {
            self.entries.pop_front();
        }
        self.entries.push_back(entry);
        self.last_event_at = Some(now);
        true
    }

    fn opacity(&self, now: Instant) -> f32 {
        let Some(last) = self.last_event_at else {
            return 0.0;
        };
        let elapsed = now.saturating_duration_since(last);
        if elapsed <= HOLD_DURATION {
            1.0
        } else if elapsed < HOLD_DURATION + FADE_DURATION {
            let fade_elapsed = elapsed - HOLD_DURATION;
            let remaining = 1.0 - fade_elapsed.as_secs_f32() / FADE_DURATION.as_secs_f32();
            remaining.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    fn next_wakeup(&self, now: Instant) -> Option<Duration> {
        let last = self.last_event_at?;
        let elapsed = now.saturating_duration_since(last);
        if elapsed < HOLD_DURATION {
            let remaining = HOLD_DURATION.saturating_sub(elapsed);
            Some(remaining.min(ACTIVE_POLL_INTERVAL))
        } else if elapsed < HOLD_DURATION + FADE_DURATION {
            Some(FADE_TICK)
        } else {
            None
        }
    }

    fn labels(&self, style: KeyDisplayStyle) -> Vec<String> {
        match style {
            KeyDisplayStyle::Current => self
                .entries
                .back()
                .map(|entry| vec![entry.current_label.clone()])
                .unwrap_or_default(),
            KeyDisplayStyle::History => self
                .entries
                .iter()
                .map(|entry| entry.history_label.clone())
                .collect(),
        }
    }
}

struct SharedControl {
    enabled: bool,
    style: KeyDisplayStyle,
    show_typing_speed: bool,
    viewport_reader: Option<HudViewportReader>,
    config_generation: u64,
    wake: Option<Thread>,
    stop: bool,
}

#[derive(Clone, PartialEq)]
struct RenderSignature {
    viewport: HudViewport,
    bubble_visible: bool,
    style: KeyDisplayStyle,
    labels: Vec<String>,
    opacity_step: u8,
    speed_visible: bool,
    kps: u32,
    cpm: u32,
    peak_kps: u32,
}

pub(crate) struct KeyDisplayService {
    control: Arc<Mutex<SharedControl>>,
    hud_consumer: HudConsumer,
    worker: Option<JoinHandle<()>>,
}

impl KeyDisplayService {
    pub(crate) fn start(
        initial_enabled: bool,
        initial_style: KeyDisplayStyle,
        initial_show_typing_speed: bool,
        subscription: StatsSubscription,
    ) -> Self {
        let (hud_producer, hud_consumer) = latest_hud_channel();
        let control = Arc::new(Mutex::new(SharedControl {
            enabled: initial_enabled,
            style: initial_style,
            show_typing_speed: initial_show_typing_speed,
            viewport_reader: None,
            config_generation: 0,
            wake: None,
            stop: false,
        }));
        let worker_control = Arc::clone(&control);
        let worker = thread::Builder::new()
            .name("bongocat-key-display".to_owned())
            .spawn(move || {
                let current_thread = thread::current();
                subscription.set_waker(current_thread.clone());
                {
                    let mut guard = worker_control
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    guard.wake = Some(current_thread);
                }
                run_worker(worker_control, subscription, hud_producer);
            })
            .ok();

        Self {
            control,
            hud_consumer,
            worker,
        }
    }

    pub(crate) fn set_config(
        &self,
        enabled: bool,
        style: KeyDisplayStyle,
        show_typing_speed: bool,
    ) {
        let wake = {
            let mut guard = self
                .control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.enabled == enabled
                && guard.style == style
                && guard.show_typing_speed == show_typing_speed
            {
                return;
            }
            guard.enabled = enabled;
            guard.style = style;
            guard.show_typing_speed = show_typing_speed;
            guard.config_generation = guard.config_generation.saturating_add(1);
            guard.wake.clone()
        };
        if let Some(thread) = wake {
            thread.unpark();
        }
    }

    pub(crate) fn attach_viewport(&self, viewport_reader: HudViewportReader) -> HudConsumer {
        let wake = {
            let mut guard = self
                .control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.viewport_reader = Some(viewport_reader);
            guard.config_generation = guard.config_generation.saturating_add(1);
            guard.wake.clone()
        };
        if let Some(thread) = wake {
            thread.unpark();
        }
        self.hud_consumer.clone()
    }

    pub(crate) fn shutdown(mut self) {
        let wake = {
            let mut guard = self
                .control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.stop = true;
            guard.wake.clone()
        };
        if let Some(thread) = wake {
            thread.unpark();
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn run_worker(
    control: Arc<Mutex<SharedControl>>,
    subscription: StatsSubscription,
    hud_producer: HudProducer,
) {
    let mut renderer: Option<KeyBubbleRenderer> = None;
    let mut font_load_attempted = false;
    let mut state = KeyDisplayState::default();
    let mut last_signature: Option<RenderSignature> = None;

    loop {
        let (stop, enabled, style, show_typing_speed, viewport_reader) = {
            let guard = control
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (
                guard.stop,
                guard.enabled,
                guard.style,
                guard.show_typing_speed,
                guard.viewport_reader.clone(),
            )
        };
        if stop {
            break;
        }

        let (events, _overflow) = subscription.drain();
        let now = Instant::now();
        for event in events {
            if let StatsEvent {
                control: StatsControl::Key(usage),
                modifiers,
                ..
            } = event
            {
                if enabled {
                    state.record_key(usage, modifiers, now);
                }
                if show_typing_speed {
                    state.record_speed(now);
                }
            }
        }
        if !enabled && state.last_event_at.is_some() {
            state.clear_bubble();
        }
        if show_typing_speed {
            state.prune_speed(now);
        } else if !state.recent_key_times.is_empty() {
            state.recent_key_times.clear();
        }

        let opacity = if enabled { state.opacity(now) } else { 0.0 };
        if opacity <= 0.01 && state.last_event_at.is_some() {
            state.clear_bubble();
        }

        let viewport = viewport_reader
            .as_ref()
            .map(HudViewportReader::latest)
            .unwrap_or_else(HudViewport::unusable);

        let bubble_visible = enabled && opacity > 0.01 && viewport.is_usable();
        let speed_visible = show_typing_speed && viewport.is_usable();

        if (bubble_visible || speed_visible) && !font_load_attempted {
            font_load_attempted = true;
            renderer = load_platform_font().ok().map(KeyBubbleRenderer::new);
        }

        if let Some(renderer) = renderer.as_ref() {
            if bubble_visible || speed_visible {
                let labels = if bubble_visible {
                    state.labels(style)
                } else {
                    Vec::new()
                };
                let opacity_step = if bubble_visible {
                    (opacity * 25.0).round() as u8
                } else {
                    0
                };
                let kps = if speed_visible {
                    state.current_kps(now)
                } else {
                    0
                };
                let cpm = if speed_visible {
                    state.current_cpm()
                } else {
                    0
                };
                let peak_kps = if speed_visible { state.peak_kps } else { 0 };
                let signature = RenderSignature {
                    viewport,
                    bubble_visible,
                    style,
                    labels,
                    opacity_step,
                    speed_visible,
                    kps,
                    cpm,
                    peak_kps,
                };
                if last_signature.as_ref() != Some(&signature) {
                    let bubble_layer = if bubble_visible {
                        let bubble_style = match style {
                            KeyDisplayStyle::Current => KeyBubbleStyle::Current,
                            KeyDisplayStyle::History => KeyBubbleStyle::History,
                        };
                        Some(renderer.render(
                            viewport,
                            bubble_style,
                            &signature.labels,
                            f32::from(signature.opacity_step) / 25.0,
                        ))
                    } else {
                        None
                    };
                    let speed_layer = if speed_visible {
                        Some(renderer.render_speed_badge(viewport, kps, cpm, peak_kps))
                    } else {
                        None
                    };
                    let combined = combine_hud_layers(speed_layer.as_ref(), bubble_layer.as_ref());
                    hud_producer.publish(combined);
                    last_signature = Some(signature);
                }
            } else if last_signature.is_some() {
                hud_producer.publish(HudLayer::empty());
                last_signature = None;
            }
        }

        let bubble_wait = enabled.then(|| state.next_wakeup(now)).flatten();
        let speed_wait = show_typing_speed
            .then(|| state.next_speed_wakeup(now))
            .flatten();
        let wait = match (bubble_wait, speed_wait) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) | (None, Some(a)) => Some(a),
            (None, None) => {
                // While speed badge is enabled but waiting for the overlay's initial
                // viewport report, poll lightly once until the first frame arrives.
                if show_typing_speed && !viewport.is_usable() {
                    Some(Duration::from_millis(250))
                } else {
                    None
                }
            }
        };
        if let Some(wait) = wait {
            thread::park_timeout(wait);
        } else {
            thread::park();
        }
    }

    hud_producer.publish(HudLayer::empty());
}

fn modifiers_contains_all(superset: PressedModifiers, subset: PressedModifiers) -> bool {
    ModifierKey::ALL
        .into_iter()
        .all(|modifier| !subset.holds(modifier) || superset.holds(modifier))
}

fn build_bubble_entry(usage: u16, modifiers: PressedModifiers) -> Option<BubbleEntry> {
    let key_label = hid_usage_key_label(usage)?;
    let is_mod = matches!(usage, 0xE0..=0xE7);

    let mut parts: Vec<&'static str> = Vec::with_capacity(5);
    let has_ctrl = modifiers.holds(ModifierKey::LeftControl)
        || modifiers.holds(ModifierKey::RightControl)
        || matches!(usage, 0xE0 | 0xE4);
    let has_shift = modifiers.holds(ModifierKey::LeftShift)
        || modifiers.holds(ModifierKey::RightShift)
        || matches!(usage, 0xE1 | 0xE5);
    let has_alt = modifiers.holds(ModifierKey::LeftAlt)
        || modifiers.holds(ModifierKey::RightAlt)
        || matches!(usage, 0xE2 | 0xE6);
    let has_meta = modifiers.holds(ModifierKey::LeftMeta)
        || modifiers.holds(ModifierKey::RightMeta)
        || matches!(usage, 0xE3 | 0xE7);

    if has_ctrl {
        parts.push("Ctrl");
    }
    if has_shift {
        parts.push("Shift");
    }
    if has_alt {
        parts.push("Alt");
    }
    if has_meta {
        parts.push(meta_label());
    }
    if !is_mod {
        parts.push(key_label);
    }

    if parts.is_empty() {
        return None;
    }

    let current_label = parts.join(" + ");
    let history_label = parts.join("+");
    let mut recorded_modifiers = modifiers;
    if let Some(modifier) = modifier_from_usage(usage) {
        recorded_modifiers.insert(modifier);
    }

    Some(BubbleEntry {
        current_label,
        history_label,
        modifier_only: is_mod,
        modifiers: recorded_modifiers,
    })
}

const fn modifier_from_usage(usage: u16) -> Option<ModifierKey> {
    match usage {
        0xE0 => Some(ModifierKey::LeftControl),
        0xE1 => Some(ModifierKey::LeftShift),
        0xE2 => Some(ModifierKey::LeftAlt),
        0xE3 => Some(ModifierKey::LeftMeta),
        0xE4 => Some(ModifierKey::RightControl),
        0xE5 => Some(ModifierKey::RightShift),
        0xE6 => Some(ModifierKey::RightAlt),
        0xE7 => Some(ModifierKey::RightMeta),
        _ => None,
    }
}

const fn meta_label() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "Cmd"
    }
    #[cfg(target_os = "windows")]
    {
        "Win"
    }
}

fn hid_usage_key_label(usage: u16) -> Option<&'static str> {
    Some(match usage {
        0x04 => "A",
        0x05 => "B",
        0x06 => "C",
        0x07 => "D",
        0x08 => "E",
        0x09 => "F",
        0x0A => "G",
        0x0B => "H",
        0x0C => "I",
        0x0D => "J",
        0x0E => "K",
        0x0F => "L",
        0x10 => "M",
        0x11 => "N",
        0x12 => "O",
        0x13 => "P",
        0x14 => "Q",
        0x15 => "R",
        0x16 => "S",
        0x17 => "T",
        0x18 => "U",
        0x19 => "V",
        0x1A => "W",
        0x1B => "X",
        0x1C => "Y",
        0x1D => "Z",
        0x1E => "1",
        0x1F => "2",
        0x20 => "3",
        0x21 => "4",
        0x22 => "5",
        0x23 => "6",
        0x24 => "7",
        0x25 => "8",
        0x26 => "9",
        0x27 => "0",
        0x28 => "Enter",
        0x29 => "Esc",
        0x2A => "Backspace",
        0x2B => "Tab",
        0x2C => "Space",
        0x2D => "-",
        0x2E => "=",
        0x2F => "[",
        0x30 => "]",
        0x31 => "\\",
        0x33 => ";",
        0x34 => "'",
        0x35 => "`",
        0x36 => ",",
        0x37 => ".",
        0x38 => "/",
        0x39 => "Caps",
        0x3A => "F1",
        0x3B => "F2",
        0x3C => "F3",
        0x3D => "F4",
        0x3E => "F5",
        0x3F => "F6",
        0x40 => "F7",
        0x41 => "F8",
        0x42 => "F9",
        0x43 => "F10",
        0x44 => "F11",
        0x45 => "F12",
        0x46 => "PrtSc",
        0x47 => "ScrLk",
        0x48 => "Pause",
        0x49 => "Ins",
        0x4A => "Home",
        0x4B => "PgUp",
        0x4C => "Del",
        0x4D => "End",
        0x4E => "PgDn",
        0x4F => "Right",
        0x50 => "Left",
        0x51 => "Down",
        0x52 => "Up",
        0x53 => "NumLk",
        0x54 => "Num/",
        0x55 => "Num*",
        0x56 => "Num-",
        0x57 => "Num+",
        0x58 => "Enter",
        0x59 => "Num1",
        0x5A => "Num2",
        0x5B => "Num3",
        0x5C => "Num4",
        0x5D => "Num5",
        0x5E => "Num6",
        0x5F => "Num7",
        0x60 => "Num8",
        0x61 => "Num9",
        0x62 => "Num0",
        0x63 => "Num.",
        0x65 => "Menu",
        0xE0 | 0xE4 => "Ctrl",
        0xE1 | 0xE5 => "Shift",
        0xE2 | 0xE6 => "Alt",
        0xE3 | 0xE7 => meta_label(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifier_followed_by_key_replaces_trailing_modifier_entry() {
        let mut state = KeyDisplayState::default();
        let t0 = Instant::now();
        let mut ctrl = PressedModifiers::NONE;
        ctrl.insert(ModifierKey::LeftControl);

        assert!(state.record_key(0xE0, ctrl, t0));
        assert_eq!(state.labels(KeyDisplayStyle::Current), vec!["Ctrl"]);
        assert_eq!(state.labels(KeyDisplayStyle::History), vec!["Ctrl"]);

        assert!(state.record_key(0x16, ctrl, t0 + Duration::from_millis(40)));
        assert_eq!(state.labels(KeyDisplayStyle::Current), vec!["Ctrl + S"]);
        assert_eq!(state.labels(KeyDisplayStyle::History), vec!["Ctrl+S"]);
    }

    #[test]
    fn history_keeps_latest_five_entries() {
        let mut state = KeyDisplayState::default();
        let t0 = Instant::now();
        for (i, usage) in [0x04, 0x05, 0x06, 0x07, 0x08, 0x09].into_iter().enumerate() {
            state.record_key(
                usage,
                PressedModifiers::NONE,
                t0 + Duration::from_millis(i as u64 * 20),
            );
        }
        assert_eq!(
            state.labels(KeyDisplayStyle::History),
            vec!["B", "C", "D", "E", "F"]
        );
        assert_eq!(state.labels(KeyDisplayStyle::Current), vec!["F"]);
    }
}
