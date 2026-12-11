//! Typed local input statistics read by the settings window.
//!
//! Only aggregate counts per local date and per physical HID usage / mouse button
//! are exposed — never keystroke sequences or typed text.

use std::collections::BTreeMap;

/// Per-button mouse click totals.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SettingsMouseButtonCounts {
    pub left: u64,
    pub right: u64,
    pub middle: u64,
    pub back: u64,
    pub forward: u64,
    pub other: u64,
}

impl SettingsMouseButtonCounts {
    pub const fn total(self) -> u64 {
        self.left
            .saturating_add(self.right)
            .saturating_add(self.middle)
            .saturating_add(self.back)
            .saturating_add(self.forward)
            .saturating_add(self.other)
    }

    pub fn add_assign(&mut self, other: Self) {
        self.left = self.left.saturating_add(other.left);
        self.right = self.right.saturating_add(other.right);
        self.middle = self.middle.saturating_add(other.middle);
        self.back = self.back.saturating_add(other.back);
        self.forward = self.forward.saturating_add(other.forward);
        self.other = self.other.saturating_add(other.other);
    }
}

/// Aggregated keyboard and mouse counts for one local hour (`0..=23`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingsHourlyInputStats {
    pub keyboard_total: u64,
    pub mouse_total: u64,
    /// Press counts keyed by USB HID Keyboard/Keypad usage ID (and Apple globe `0xff03`).
    pub keys: BTreeMap<u16, u64>,
    pub mouse_buttons: SettingsMouseButtonCounts,
}

impl SettingsHourlyInputStats {
    pub const fn total(&self) -> u64 {
        self.keyboard_total.saturating_add(self.mouse_total)
    }
}

/// Aggregated keyboard and mouse counts for one local calendar date (`YYYY-MM-DD`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingsDailyInputStats {
    pub date: String,
    pub keyboard_total: u64,
    pub mouse_total: u64,
    /// Press counts keyed by USB HID Keyboard/Keypad usage ID (and Apple globe `0xff03`).
    pub keys: BTreeMap<u16, u64>,
    pub mouse_buttons: SettingsMouseButtonCounts,
    /// Highest 1-second keyboard press rate (KPS) observed on this date.
    pub peak_kps: u32,
    /// Per-hour breakdown keyed by local hour (`0..=23`).
    pub hours: BTreeMap<u8, SettingsHourlyInputStats>,
}

impl SettingsDailyInputStats {
    pub const fn total(&self) -> u64 {
        self.keyboard_total.saturating_add(self.mouse_total)
    }
}

/// Complete local input statistics snapshot for the settings statistics view.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SettingsInputStatsSnapshot {
    /// Current local calendar date (`YYYY-MM-DD`).
    pub today: String,
    /// Current local 24-hour clock hour (`0..=23`).
    pub current_hour: u8,
    /// Daily buckets in ascending date order.
    pub days: Vec<SettingsDailyInputStats>,
    pub lifetime_keyboard_total: u64,
    pub lifetime_mouse_total: u64,
    pub lifetime_keys: BTreeMap<u16, u64>,
    pub lifetime_mouse_buttons: SettingsMouseButtonCounts,
    /// Keyboard presses recorded in the trailing 1-second window.
    pub current_kps: u32,
    /// Keyboard presses recorded in the trailing 60-second window.
    pub current_cpm: u32,
    /// Highest 1-second KPS observed today.
    pub today_peak_kps: u32,
    /// Highest 1-second KPS observed across all recorded days.
    pub lifetime_peak_kps: u32,
}
