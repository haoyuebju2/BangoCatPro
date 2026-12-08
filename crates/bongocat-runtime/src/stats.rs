//! Bounded, non-blocking physical press events for local input statistics.

use crate::{
    InputControl, InputEdge, InputEvent, InputSource, MonotonicMillis, MouseButton,
    PressedModifiers,
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, Weak},
    thread::Thread,
};

const MAX_BUFFERED_STATS_EVENTS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatsControl {
    Key(u16),
    Mouse(MouseButton),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatsEvent {
    pub control: StatsControl,
    pub modifiers: PressedModifiers,
    pub at: MonotonicMillis,
}

impl StatsEvent {
    pub(crate) fn captured_down(event: &InputEvent) -> Option<Self> {
        let InputEvent::Edge {
            control,
            edge: InputEdge::Down,
            source: InputSource::Capture,
            at,
        } = event
        else {
            return None;
        };
        let control = match *control {
            InputControl::Key(key) => StatsControl::Key(key.hid_usage()),
            InputControl::Mouse(button) => StatsControl::Mouse(button),
            InputControl::Gamepad(_) => return None,
        };
        Some(Self {
            control,
            modifiers: PressedModifiers::NONE,
            at: *at,
        })
    }
}

#[derive(Default)]
struct State {
    events: VecDeque<StatsEvent>,
    overflow: u64,
    wake: Option<Thread>,
}

#[derive(Default)]
pub(crate) struct StatsPublisher(Mutex<Vec<Weak<Mutex<State>>>>);

/// Subscriber that receives newly captured physical key/mouse presses without
/// blocking the runtime worker.
#[derive(Clone)]
pub struct StatsSubscription(Arc<Mutex<State>>);

impl StatsPublisher {
    pub(crate) fn subscribe(&self) -> StatsSubscription {
        let state = Arc::new(Mutex::new(State::default()));
        let mut subscribers = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        subscribers.retain(|weak| weak.strong_count() > 0);
        subscribers.push(Arc::downgrade(&state));
        StatsSubscription(state)
    }

    pub(crate) fn publish(&self, event: StatsEvent) {
        let active: Vec<Arc<Mutex<State>>> = {
            let mut subscribers = self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            subscribers.retain(|weak| weak.strong_count() > 0);
            subscribers.iter().filter_map(Weak::upgrade).collect()
        };
        for state in active {
            let mut state = state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.events.len() == MAX_BUFFERED_STATS_EVENTS {
                state.overflow = state.overflow.saturating_add(1);
                state.events.pop_front();
            }
            state.events.push_back(event);
            if let Some(wake) = &state.wake {
                wake.unpark();
            }
        }
    }
}

impl StatsSubscription {
    pub fn set_waker(&self, thread: Thread) {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.wake = Some(thread.clone());
        if !state.events.is_empty() {
            thread.unpark();
        }
    }

    pub fn drain(&self) -> (Vec<StatsEvent>, u64) {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (state.events.drain(..).collect(), state.overflow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PhysicalKey;

    #[test]
    fn captured_down_ignores_releases_and_reconciliation() {
        let down = InputEvent::Edge {
            control: InputControl::Key(PhysicalKey::KEY_A),
            edge: InputEdge::Down,
            source: InputSource::Capture,
            at: MonotonicMillis::new(10),
        };
        assert_eq!(
            StatsEvent::captured_down(&down),
            Some(StatsEvent {
                control: StatsControl::Key(0x04),
                modifiers: PressedModifiers::NONE,
                at: MonotonicMillis::new(10),
            })
        );

        let up = InputEvent::Edge {
            control: InputControl::Key(PhysicalKey::KEY_A),
            edge: InputEdge::Up,
            source: InputSource::Capture,
            at: MonotonicMillis::new(11),
        };
        assert!(StatsEvent::captured_down(&up).is_none());

        let mouse = InputEvent::Edge {
            control: InputControl::Mouse(MouseButton::Right),
            edge: InputEdge::Down,
            source: InputSource::Capture,
            at: MonotonicMillis::new(12),
        };
        assert_eq!(
            StatsEvent::captured_down(&mouse),
            Some(StatsEvent {
                control: StatsControl::Mouse(MouseButton::Right),
                modifiers: PressedModifiers::NONE,
                at: MonotonicMillis::new(12),
            })
        );
    }
}
