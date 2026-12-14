//! Local keyboard and mouse input statistics page:
//! summary cards, clickable daily activity bars, ANSI keyboard heatmap,
//! mouse button breakdown, and top-key ranking.

use super::*;
use bongocat_platform::LocalCalendarDate;
use gpui_kit::component::{Sizable as _, tag::Tag, tooltip::Tooltip};
use gpui_kit::{AnyElement, assets::IconName};

const CALENDAR_WEEKS: usize = 53;
const MAX_CALENDAR_SEGMENTS: usize = 20;

/// Selected single day or inclusive continuous date range (`YYYY-MM-DD`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StatsDateSelection {
    pub(crate) anchor: String,
    pub(crate) start: String,
    pub(crate) end: String,
}

impl StatsDateSelection {
    pub(crate) fn single(date: String) -> Self {
        Self {
            anchor: date.clone(),
            start: date.clone(),
            end: date,
        }
    }

    pub(crate) fn extend_to(&self, date: String) -> Self {
        let (start, end) = if date <= self.anchor {
            (date, self.anchor.clone())
        } else {
            (self.anchor.clone(), date)
        };
        Self {
            anchor: self.anchor.clone(),
            start,
            end,
        }
    }

    pub(crate) fn is_single(&self) -> bool {
        self.start == self.end
    }

    pub(crate) fn contains(&self, date: &str) -> bool {
        date >= self.start.as_str() && date <= self.end.as_str()
    }
}

/// Selected single hour or inclusive continuous hour range (`(YYYY-MM-DD, 0..=23)`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StatsHourSelection {
    pub(crate) anchor: (String, u8),
    pub(crate) start: (String, u8),
    pub(crate) end: (String, u8),
}

impl StatsHourSelection {
    pub(crate) fn single(date: String, hour: u8) -> Self {
        let slot = (date, hour.min(23));
        Self {
            anchor: slot.clone(),
            start: slot.clone(),
            end: slot,
        }
    }

    pub(crate) fn extend_to(&self, date: String, hour: u8) -> Self {
        let slot = (date, hour.min(23));
        let (start, end) = if slot <= self.anchor {
            (slot, self.anchor.clone())
        } else {
            (self.anchor.clone(), slot)
        };
        Self {
            anchor: self.anchor.clone(),
            start,
            end,
        }
    }

    pub(crate) fn is_single(&self) -> bool {
        self.start == self.end
    }

    pub(crate) fn contains(&self, date: &str, hour: u8) -> bool {
        let cmp_start = (date, hour) >= (self.start.0.as_str(), self.start.1);
        let cmp_end = (date, hour) <= (self.end.0.as_str(), self.end.1);
        cmp_start && cmp_end
    }
}

/// Active drill-down selection on the statistics page (either days or hours).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum StatsSelection {
    Dates(StatsDateSelection),
    Hours(StatsHourSelection),
}

impl StatsSelection {
    fn as_dates(&self) -> Option<&StatsDateSelection> {
        match self {
            Self::Dates(selection) => Some(selection),
            Self::Hours(_) => None,
        }
    }

    fn as_hours(&self) -> Option<&StatsHourSelection> {
        match self {
            Self::Hours(selection) => Some(selection),
            Self::Dates(_) => None,
        }
    }
}

/// Time window selected on the statistics page.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum StatsRange {
    #[default]
    Today,
    Last24Hours,
    Last7Days,
    Last30Days,
    AllTime,
}

impl StatsRange {
    const ALL: [Self; 5] = [
        Self::Today,
        Self::Last24Hours,
        Self::Last7Days,
        Self::Last30Days,
        Self::AllTime,
    ];

    const fn id(self) -> &'static str {
        match self {
            Self::Today => "stats-range-today",
            Self::Last24Hours => "stats-range-24h",
            Self::Last7Days => "stats-range-7d",
            Self::Last30Days => "stats-range-30d",
            Self::AllTime => "stats-range-all",
        }
    }

    const fn label_key(self) -> &'static str {
        match self {
            Self::Today => "stats.range.today",
            Self::Last24Hours => "stats.range.last_24_hours",
            Self::Last7Days => "stats.range.last_7_days",
            Self::Last30Days => "stats.range.last_30_days",
            Self::AllTime => "stats.range.all_time",
        }
    }

    const fn is_hourly(self) -> bool {
        matches!(self, Self::Today | Self::Last24Hours)
    }

    const fn chart_days(self) -> usize {
        match self {
            Self::Today | Self::Last24Hours | Self::Last7Days => 7,
            Self::Last30Days | Self::AllTime => 14,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct HourlyBar {
    date: String,
    hour: u8,
    keyboard: u64,
    mouse: u64,
    is_current: bool,
    is_future: bool,
}

impl HourlyBar {
    const fn total(&self) -> u64 {
        self.keyboard.saturating_add(self.mouse)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct DailyBar {
    date: String,
    short_label: String,
    keyboard: u64,
    mouse: u64,
}

impl DailyBar {
    const fn total(&self) -> u64 {
        self.keyboard.saturating_add(self.mouse)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct AggregatedStats {
    keyboard_total: u64,
    mouse_total: u64,
    active_days: usize,
    active_hours: usize,
    keys: BTreeMap<u16, u64>,
    mouse_buttons: SettingsMouseButtonCounts,
    top_keys: Vec<(u16, u64)>,
    daily_bars: Vec<DailyBar>,
    hourly_bars: Vec<HourlyBar>,
}

impl AggregatedStats {
    const fn total(&self) -> u64 {
        self.keyboard_total.saturating_add(self.mouse_total)
    }
}

#[derive(Clone, Copy)]
struct HeatmapKey {
    usage: u16,
    label: &'static str,
    weight: f32,
}

const HEATMAP_ROWS: &[&[HeatmapKey]] = &[
    &[
        HeatmapKey {
            usage: 0x29,
            label: "Esc",
            weight: 1.2,
        },
        HeatmapKey {
            usage: 0x3a,
            label: "F1",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x3b,
            label: "F2",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x3c,
            label: "F3",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x3d,
            label: "F4",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x3e,
            label: "F5",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x3f,
            label: "F6",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x40,
            label: "F7",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x41,
            label: "F8",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x42,
            label: "F9",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x43,
            label: "F10",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x44,
            label: "F11",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x45,
            label: "F12",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x4c,
            label: "Del",
            weight: 1.3,
        },
    ],
    &[
        HeatmapKey {
            usage: 0x35,
            label: "`",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x1e,
            label: "1",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x1f,
            label: "2",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x20,
            label: "3",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x21,
            label: "4",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x22,
            label: "5",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x23,
            label: "6",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x24,
            label: "7",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x25,
            label: "8",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x26,
            label: "9",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x27,
            label: "0",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x2d,
            label: "-",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x2e,
            label: "=",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x2a,
            label: "Bksp",
            weight: 2.0,
        },
    ],
    &[
        HeatmapKey {
            usage: 0x2b,
            label: "Tab",
            weight: 1.5,
        },
        HeatmapKey {
            usage: 0x14,
            label: "Q",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x1a,
            label: "W",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x08,
            label: "E",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x15,
            label: "R",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x17,
            label: "T",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x1c,
            label: "Y",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x18,
            label: "U",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x0c,
            label: "I",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x12,
            label: "O",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x13,
            label: "P",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x2f,
            label: "[",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x30,
            label: "]",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x31,
            label: "\\",
            weight: 1.5,
        },
    ],
    &[
        HeatmapKey {
            usage: 0x39,
            label: "Caps",
            weight: 1.8,
        },
        HeatmapKey {
            usage: 0x04,
            label: "A",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x16,
            label: "S",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x07,
            label: "D",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x09,
            label: "F",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x0a,
            label: "G",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x0b,
            label: "H",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x0d,
            label: "J",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x0e,
            label: "K",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x0f,
            label: "L",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x33,
            label: ";",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x34,
            label: "'",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x28,
            label: "Enter",
            weight: 2.2,
        },
    ],
    &[
        HeatmapKey {
            usage: 0xe1,
            label: "Shift",
            weight: 2.25,
        },
        HeatmapKey {
            usage: 0x1d,
            label: "Z",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x1b,
            label: "X",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x06,
            label: "C",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x19,
            label: "V",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x05,
            label: "B",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x11,
            label: "N",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x10,
            label: "M",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x36,
            label: ",",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x37,
            label: ".",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x38,
            label: "/",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0xe5,
            label: "RShift",
            weight: 2.75,
        },
    ],
    &[
        HeatmapKey {
            usage: 0xe0,
            label: "Ctrl",
            weight: 1.25,
        },
        HeatmapKey {
            usage: 0xe3,
            label: "Win",
            weight: 1.15,
        },
        HeatmapKey {
            usage: 0xe2,
            label: "Alt",
            weight: 1.15,
        },
        HeatmapKey {
            usage: 0x2c,
            label: "Space",
            weight: 5.2,
        },
        HeatmapKey {
            usage: 0xe6,
            label: "RAlt",
            weight: 1.15,
        },
        HeatmapKey {
            usage: 0xe4,
            label: "RCtrl",
            weight: 1.15,
        },
        HeatmapKey {
            usage: 0x50,
            label: "←",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x52,
            label: "↑",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x51,
            label: "↓",
            weight: 1.0,
        },
        HeatmapKey {
            usage: 0x4f,
            label: "→",
            weight: 1.0,
        },
    ],
];

pub(super) fn content(
    view: &mut SettingsView,
    window: &mut Window,
    cx: &mut Context<SettingsView>,
    tokens: Tokens,
) -> AnyElement {
    let language = view.display_language();
    let locale = language.catalog_locale();
    let viewport_width = f32::from(window.viewport_size().width);
    let range = view.input_stats_range;
    let selection = view.input_stats_selection.clone();
    let calendar_expanded = view.input_stats_calendar_expanded;
    let calendar_width = view.input_stats_calendar_width;
    let reset_confirm_open = view.input_stats_reset_confirm_open;
    let stats_snapshot = view.input_stats.clone().unwrap_or_default();
    let aggregated = aggregate_stats(&stats_snapshot, range, selection.as_ref());
    let has_any_lifetime =
        stats_snapshot.lifetime_keyboard_total > 0 || stats_snapshot.lifetime_mouse_total > 0;
    let view_handle = cx.entity();

    let mut range_bar = div().flex().flex_wrap().items_center().gap_1();
    for option in StatsRange::ALL {
        let is_active = selection.is_none() && range == option;
        let handle = view_handle.clone();
        let button = Button::new(option.id())
            .small()
            .label(bongocat_i18n::text(locale, option.label_key()))
            .with_variant(if is_active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            })
            .on_click(move |_, _, cx| {
                handle.update(cx, |view, cx| {
                    view.set_input_stats_range(option, cx);
                });
            });
        range_bar = range_bar.child(button);
    }

    if let Some(active_selection) = selection.as_ref() {
        let clear_handle = view_handle.clone();
        let selection_label = match active_selection {
            StatsSelection::Dates(date_sel) => {
                if date_sel.is_single() {
                    bongocat_i18n::format_text(
                        locale,
                        "stats.selected_day.label",
                        &[("date", date_sel.start.clone())],
                    )
                } else {
                    bongocat_i18n::format_text(
                        locale,
                        "stats.selected_range.label",
                        &[
                            ("start", date_sel.start.clone()),
                            ("end", date_sel.end.clone()),
                        ],
                    )
                }
            }
            StatsSelection::Hours(hour_sel) => {
                if hour_sel.is_single() {
                    let slot = format!("{} {:02}:00", hour_sel.start.0, hour_sel.start.1);
                    bongocat_i18n::format_text(
                        locale,
                        "stats.selected_hour.label",
                        &[("slot", slot)],
                    )
                } else if hour_sel.start.0 == hour_sel.end.0 {
                    let start = format!("{:02}:00", hour_sel.start.1);
                    let end = format!("{:02}:59", hour_sel.end.1);
                    bongocat_i18n::format_text(
                        locale,
                        "stats.selected_hour_range.label",
                        &[("start", start), ("end", end)],
                    )
                } else {
                    let start = format!(
                        "{} {:02}:00",
                        short_month_day(&hour_sel.start.0),
                        hour_sel.start.1
                    );
                    let end = format!(
                        "{} {:02}:59",
                        short_month_day(&hour_sel.end.0),
                        hour_sel.end.1
                    );
                    bongocat_i18n::format_text(
                        locale,
                        "stats.selected_hour_range.label",
                        &[("start", start), ("end", end)],
                    )
                }
            }
        };
        range_bar = range_bar
            .child(Tag::info().outline().small().child(selection_label))
            .child(
                Button::new("stats-clear-selected-day")
                    .small()
                    .ghost()
                    .label(bongocat_i18n::text(locale, "stats.selected_day.clear"))
                    .on_click(move |_, _, cx| {
                        clear_handle.update(cx, |view, cx| {
                            view.clear_input_stats_selected_date(cx);
                        });
                    }),
            );
    }

    let refresh_handle = view_handle.clone();
    let refresh_button = Button::new("stats-refresh")
        .small()
        .ghost()
        .icon(IconName::RefreshCw)
        .tooltip(bongocat_i18n::text(locale, "stats.actions.refresh"))
        .on_click(move |_, _, cx| {
            refresh_handle.update(cx, |view, cx| {
                view.refresh_input_stats(cx);
            });
        });

    let reset_button = PopConfirm::new(
        "stats-reset-confirmation",
        bongocat_i18n::text(locale, "stats.actions.reset_prompt"),
    )
    .anchor(Anchor::BottomRight)
    .arrow(true)
    .icon(IconName::TriangleAlert, tokens.danger)
    .confirm_label(bongocat_i18n::text(locale, "stats.actions.reset_confirm"))
    .cancel_label(bongocat_i18n::text(locale, "stats.actions.reset_cancel"))
    .trigger(
        Button::new("stats-reset-trigger")
            .small()
            .danger()
            .outline()
            .icon(IconName::Trash)
            .label(bongocat_i18n::text(locale, "stats.actions.reset"))
            .disabled(!has_any_lifetime),
    )
    .open(reset_confirm_open)
    .on_open_change(cx.listener(|view, open: &bool, _, cx| {
        view.input_stats_reset_confirm_open = *open;
        cx.notify();
    }))
    .on_confirm({
        let weak = cx.entity().downgrade();
        move |_, cx| {
            let _ = weak.update(cx, |view, cx| {
                view.input_stats_reset_confirm_open = false;
                view.reset_input_stats(cx);
            });
        }
    });

    let toolbar = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(range_bar)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(refresh_button)
                .child(reset_button),
        );

    let top_key_summary = aggregated
        .top_keys
        .first()
        .map(|&(usage, count)| {
            (
                hid_key_name(usage),
                format!(
                    "{} ({})",
                    format_count(count),
                    format_percent(count, aggregated.keyboard_total)
                ),
            )
        })
        .unwrap_or_else(|| {
            (
                bongocat_i18n::text(locale, "stats.summary.none").to_owned(),
                String::new(),
            )
        });

    let summary_cards = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap_3()
        .child(summary_card(
            bongocat_i18n::text(locale, "stats.summary.keyboard"),
            format_count(aggregated.keyboard_total),
            if aggregated.total() > 0 {
                format_percent(aggregated.keyboard_total, aggregated.total())
            } else {
                String::new()
            },
            tokens,
        ))
        .child(summary_card(
            bongocat_i18n::text(locale, "stats.summary.mouse"),
            format_count(aggregated.mouse_total),
            if aggregated.total() > 0 {
                format_percent(aggregated.mouse_total, aggregated.total())
            } else {
                String::new()
            },
            tokens,
        ))
        .child(summary_card(
            bongocat_i18n::text(locale, "stats.summary.total"),
            format_count(aggregated.total()),
            if matches!(selection, Some(StatsSelection::Hours(_)))
                || range == StatsRange::Last24Hours
                || (range == StatsRange::Today && aggregated.active_hours > 0)
            {
                bongocat_i18n::format_text(
                    locale,
                    "stats.summary.active_hours",
                    &[("count", aggregated.active_hours.to_string())],
                )
            } else {
                bongocat_i18n::format_text(
                    locale,
                    "stats.summary.active_days",
                    &[("count", aggregated.active_days.to_string())],
                )
            },
            tokens,
        ))
        .child(summary_card(
            bongocat_i18n::text(locale, "stats.summary.top_key"),
            top_key_summary.0,
            top_key_summary.1,
            tokens,
        ));

    let speed_cards = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap_3()
        .child(summary_card(
            bongocat_i18n::text(locale, "stats.speed.current_kps"),
            format_count(u64::from(stats_snapshot.current_kps)),
            bongocat_i18n::text(locale, "stats.speed.kps_unit").to_owned(),
            tokens,
        ))
        .child(summary_card(
            bongocat_i18n::text(locale, "stats.speed.current_cpm"),
            format_count(u64::from(stats_snapshot.current_cpm)),
            bongocat_i18n::text(locale, "stats.speed.cpm_unit").to_owned(),
            tokens,
        ))
        .child(summary_card(
            bongocat_i18n::text(locale, "stats.speed.today_peak"),
            format_count(u64::from(stats_snapshot.today_peak_kps)),
            bongocat_i18n::text(locale, "stats.speed.kps_unit").to_owned(),
            tokens,
        ))
        .child(summary_card(
            bongocat_i18n::text(locale, "stats.speed.lifetime_peak"),
            format_count(u64::from(stats_snapshot.lifetime_peak_kps)),
            bongocat_i18n::text(locale, "stats.speed.kps_unit").to_owned(),
            tokens,
        ));

    let daily_section: AnyElement = if range == StatsRange::AllTime {
        render_calendar_heatmap(
            &stats_snapshot,
            selection.as_ref().and_then(StatsSelection::as_dates),
            calendar_expanded,
            calendar_width,
            viewport_width,
            view_handle,
            locale,
            tokens,
            cx,
        )
        .into_any_element()
    } else if range.is_hourly() {
        render_hourly_chart(
            &aggregated.hourly_bars,
            range,
            selection.as_ref().and_then(StatsSelection::as_hours),
            view_handle,
            locale,
            tokens,
        )
        .into_any_element()
    } else {
        render_daily_chart(
            &aggregated.daily_bars,
            selection.as_ref().and_then(StatsSelection::as_dates),
            &stats_snapshot.today,
            view_handle,
            locale,
            tokens,
        )
        .into_any_element()
    };

    let heatmap_section = render_keyboard_heatmap(&aggregated.keys, locale, tokens, cx);

    let bottom_row = div()
        .w_full()
        .flex()
        .flex_wrap()
        .gap_3()
        .child(render_mouse_breakdown(
            aggregated.mouse_buttons,
            aggregated.mouse_total,
            locale,
            tokens,
        ))
        .child(render_top_keys(
            &aggregated.top_keys,
            aggregated.keyboard_total,
            locale,
            tokens,
        ));

    let mut page = div()
        .w_full()
        .flex()
        .flex_col()
        .gap_4()
        .child(toolbar)
        .child(summary_cards)
        .child(speed_cards)
        .child(daily_section)
        .child(heatmap_section)
        .child(bottom_row);

    if aggregated.total() == 0 {
        page = page.child(
            div()
                .w_full()
                .px_4()
                .py_3()
                .rounded(px(8.0))
                .border_1()
                .border_color(tokens.border)
                .bg(tokens.canvas)
                .text_xs()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "stats.empty")),
        );
    }

    page.into_any_element()
}

fn summary_card(
    title: &'static str,
    value: String,
    subtitle: String,
    tokens: Tokens,
) -> impl IntoElement {
    div()
        .flex_1()
        .min_w(px(120.0))
        .p_3()
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_xs().text_color(tokens.muted).child(title))
        .child(
            div()
                .text_lg()
                .font_semibold()
                .text_color(tokens.text)
                .child(value),
        )
        .when(!subtitle.is_empty(), |card| {
            card.child(div().text_xs().text_color(tokens.muted).child(subtitle))
        })
}

fn render_hourly_chart(
    bars: &[HourlyBar],
    range: StatsRange,
    selection: Option<&StatsHourSelection>,
    view: Entity<SettingsView>,
    locale: &'static str,
    tokens: Tokens,
) -> impl IntoElement {
    let max_total = bars.iter().map(HourlyBar::total).max().unwrap_or(0);
    let max_bar_height = 104.0_f32;
    let keyboard_color = tokens.accent;
    let mouse_color = tokens.accent.opacity(0.42);
    let title_key = if range == StatsRange::Last24Hours {
        "stats.hourly.title_24h"
    } else {
        "stats.hourly.title_today"
    };

    let header = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(tokens.text)
                        .child(bongocat_i18n::text(locale, title_key)),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(tokens.muted)
                        .child(bongocat_i18n::text(locale, "stats.hourly.hint")),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .text_xs()
                .text_color(tokens.muted)
                .child(legend_swatch(
                    keyboard_color,
                    bongocat_i18n::text(locale, "stats.daily.legend_keyboard"),
                ))
                .child(legend_swatch(
                    mouse_color,
                    bongocat_i18n::text(locale, "stats.daily.legend_mouse"),
                )),
        );

    let mut columns = div().w_full().flex().items_end().gap(px(2.0)).pt_2();

    for (index, bar) in bars.iter().enumerate() {
        let total = bar.total();
        let is_selected = selection.is_some_and(|sel| sel.contains(&bar.date, bar.hour));
        let total_height = if max_total == 0 || total == 0 {
            0.0_f32
        } else {
            ((total as f32 / max_total as f32) * max_bar_height).max(4.0)
        };
        let keyboard_height = if total == 0 {
            0.0_f32
        } else {
            total_height * (bar.keyboard as f32 / total as f32)
        };
        let mouse_height = (total_height - keyboard_height).max(0.0);

        let hour_two = format!("{:02}", bar.hour);
        let tooltip_text: SharedString = if total > 0 {
            bongocat_i18n::format_text(
                locale,
                "stats.hourly.tooltip_hour",
                &[
                    ("date", bar.date.clone()),
                    ("hour", hour_two.clone()),
                    ("total", format_count(total)),
                    ("keyboard", format_count(bar.keyboard)),
                    ("mouse", format_count(bar.mouse)),
                ],
            )
            .into()
        } else {
            bongocat_i18n::format_text(
                locale,
                "stats.hourly.tooltip_empty",
                &[("date", bar.date.clone()), ("hour", hour_two.clone())],
            )
            .into()
        };

        let stack =
            div()
                .w_full()
                .h(px(max_bar_height))
                .flex()
                .flex_col()
                .justify_end()
                .items_center()
                .child(
                    div()
                        .w_full()
                        .max_w(px(18.0))
                        .rounded_t(px(3.0))
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .when(mouse_height > 0.5, |el| {
                            el.child(div().w_full().h(px(mouse_height)).bg(mouse_color))
                        })
                        .when(keyboard_height > 0.5, |el| {
                            el.child(div().w_full().h(px(keyboard_height)).bg(keyboard_color))
                        })
                        .when(total == 0, |el| {
                            el.child(div().w_full().h(px(2.0)).rounded_full().bg(
                                if bar.is_future {
                                    tokens.border.opacity(0.4)
                                } else {
                                    tokens.border
                                },
                            ))
                        }),
                );

        let show_label = index % 2 == 0
            || bar.is_current
            || is_selected
            || (range == StatsRange::Last24Hours && bar.hour == 0);
        let label_text = if show_label { hour_two } else { String::new() };

        let date_for_click = bar.date.clone();
        let hour_for_click = bar.hour;
        let view_for_click = view.clone();
        let is_future = bar.is_future;

        let mut col = div()
            .id(("stats-hourly-bar", index))
            .flex_1()
            .min_w_0()
            .py_1()
            .rounded(px(5.0))
            .border_1()
            .border_color(if is_selected {
                tokens.accent
            } else {
                tokens.canvas.opacity(0.0)
            })
            .bg(if is_selected {
                tokens.accent.opacity(0.10)
            } else {
                tokens.canvas.opacity(0.0)
            })
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .tooltip(move |window, cx| Tooltip::new(tooltip_text.clone()).build(window, cx))
            .child(stack)
            .child(
                div()
                    .h(px(14.0))
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(if is_selected || bar.is_current {
                        tokens.accent
                    } else if is_future {
                        tokens.muted.opacity(0.55)
                    } else {
                        tokens.muted
                    })
                    .when(is_selected || bar.is_current, |el| el.font_semibold())
                    .child(label_text),
            );

        if !is_future {
            col = col
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                    let clicked_date = date_for_click.clone();
                    let extend = event.modifiers.shift;
                    view_for_click.update(cx, |view, cx| {
                        view.select_input_stats_hour(clicked_date, hour_for_click, extend, cx);
                    });
                });
        }

        columns = columns.child(col);
    }

    div()
        .w_full()
        .p_4()
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
        .flex()
        .flex_col()
        .gap_2()
        .child(header)
        .child(columns)
}

fn short_month_day(ymd: &str) -> &str {
    ymd.get(5..10).unwrap_or(ymd)
}

fn render_daily_chart(
    bars: &[DailyBar],
    selection: Option<&StatsDateSelection>,
    today: &str,
    view: Entity<SettingsView>,
    locale: &'static str,
    tokens: Tokens,
) -> impl IntoElement {
    let max_total = bars.iter().map(DailyBar::total).max().unwrap_or(0);
    let max_bar_height = 96.0_f32;
    let keyboard_color = tokens.accent;
    let mouse_color = tokens.accent.opacity(0.42);

    let header = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(tokens.text)
                        .child(bongocat_i18n::text(locale, "stats.daily.title")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(tokens.muted)
                        .child(bongocat_i18n::text(locale, "stats.daily.hint")),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .text_xs()
                .text_color(tokens.muted)
                .child(legend_swatch(
                    keyboard_color,
                    bongocat_i18n::text(locale, "stats.daily.legend_keyboard"),
                ))
                .child(legend_swatch(
                    mouse_color,
                    bongocat_i18n::text(locale, "stats.daily.legend_mouse"),
                )),
        );

    let mut columns = div().w_full().flex().items_end().gap_1().pt_2();

    for (index, bar) in bars.iter().enumerate() {
        let total = bar.total();
        let is_selected = selection.is_some_and(|sel| sel.contains(&bar.date));
        let is_today = bar.date == today;

        let total_height = if max_total == 0 || total == 0 {
            0.0_f32
        } else {
            ((total as f32 / max_total as f32) * max_bar_height).max(4.0)
        };
        let keyboard_height = if total == 0 {
            0.0_f32
        } else {
            total_height * (bar.keyboard as f32 / total as f32)
        };
        let mouse_height = (total_height - keyboard_height).max(0.0);

        let date_for_click = bar.date.clone();
        let view_for_click = view.clone();

        let stack = div()
            .w_full()
            .h(px(max_bar_height))
            .flex()
            .flex_col()
            .justify_end()
            .items_center()
            .child(
                div()
                    .w(px(22.0))
                    .max_w_full()
                    .rounded_t(px(4.0))
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .when(mouse_height > 0.5, |el| {
                        el.child(div().w_full().h(px(mouse_height)).bg(mouse_color))
                    })
                    .when(keyboard_height > 0.5, |el| {
                        el.child(div().w_full().h(px(keyboard_height)).bg(keyboard_color))
                    })
                    .when(total == 0, |el| {
                        el.child(div().w_full().h(px(2.0)).rounded_full().bg(tokens.border))
                    }),
            );

        let count_label = if total > 0 {
            format_compact_count(total)
        } else {
            String::new()
        };

        let col = div()
            .id(("stats-daily-bar", index))
            .flex_1()
            .min_w_0()
            .px_0p5()
            .py_1()
            .rounded(px(6.0))
            .border_1()
            .border_color(if is_selected {
                tokens.accent
            } else {
                tokens.canvas.opacity(0.0)
            })
            .bg(if is_selected {
                tokens.accent.opacity(0.10)
            } else {
                tokens.canvas.opacity(0.0)
            })
            .cursor_pointer()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                let clicked = date_for_click.clone();
                let extend = event.modifiers.shift;
                view_for_click.update(cx, |view, cx| {
                    view.select_input_stats_date(clicked, extend, cx);
                });
            })
            .child(
                div()
                    .h(px(14.0))
                    .text_xs()
                    .text_color(if is_selected {
                        tokens.accent
                    } else {
                        tokens.muted
                    })
                    .child(count_label),
            )
            .child(stack)
            .child(
                div()
                    .text_xs()
                    .text_color(if is_selected || is_today {
                        tokens.text
                    } else {
                        tokens.muted
                    })
                    .when(is_selected || is_today, |el| el.font_semibold())
                    .child(bar.short_label.clone()),
            );

        columns = columns.child(col);
    }

    div()
        .w_full()
        .p_4()
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
        .flex()
        .flex_col()
        .gap_2()
        .child(header)
        .child(columns)
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CalendarDayCell {
    ymd: String,
    month: u8,
    day: u8,
    keyboard: u64,
    mouse: u64,
}

impl CalendarDayCell {
    const fn total(&self) -> u64 {
        self.keyboard.saturating_add(self.mouse)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CalendarHeatmapSegment {
    start_ymd: String,
    end_ymd: String,
    keyboard_total: u64,
    mouse_total: u64,
    /// 53 weekly columns, each holding Monday (0) through Sunday (6).
    /// Days beyond `end_ymd` in the latest week are `None`.
    weeks: Vec<[Option<CalendarDayCell>; 7]>,
    /// Month number (`1..=12`) anchored to the week column where that month label should render.
    month_labels: Vec<Option<u8>>,
}

impl CalendarHeatmapSegment {
    const fn total(&self) -> u64 {
        self.keyboard_total.saturating_add(self.mouse_total)
    }
}

fn build_calendar_segments(
    anchor: LocalCalendarDate,
    days: &[SettingsDailyInputStats],
) -> (Vec<CalendarHeatmapSegment>, u64) {
    let day_lookup: BTreeMap<&str, &SettingsDailyInputStats> =
        days.iter().map(|day| (day.date.as_str(), day)).collect();
    let max_day_total = days
        .iter()
        .map(SettingsDailyInputStats::total)
        .max()
        .unwrap_or(0);
    let earliest_recorded = days
        .iter()
        .filter(|day| day.total() > 0)
        .filter_map(|day| LocalCalendarDate::parse_ymd(&day.date))
        .min();

    let this_week_monday = anchor.add_days(-i32::from(anchor.weekday_mon0()));
    let mut seg_start = this_week_monday.add_days(-((CALENDAR_WEEKS as i32 - 1) * 7));
    let mut seg_end = anchor;
    let mut segments = Vec::new();

    for _ in 0..MAX_CALENDAR_SEGMENTS {
        segments.push(build_one_calendar_segment(seg_start, seg_end, &day_lookup));
        let Some(earliest) = earliest_recorded else {
            break;
        };
        if earliest >= seg_start {
            break;
        }
        seg_end = seg_start.previous_day();
        seg_start = seg_end.add_days(-((CALENDAR_WEEKS as i32) * 7 - 1));
    }

    (segments, max_day_total)
}

fn build_one_calendar_segment(
    start: LocalCalendarDate,
    end: LocalCalendarDate,
    day_lookup: &BTreeMap<&str, &SettingsDailyInputStats>,
) -> CalendarHeatmapSegment {
    let mut weeks = Vec::with_capacity(CALENDAR_WEEKS);
    let mut keyboard_total = 0_u64;
    let mut mouse_total = 0_u64;

    for week in 0..CALENDAR_WEEKS {
        let mut column: [Option<CalendarDayCell>; 7] = std::array::from_fn(|_| None);
        for (dow, slot) in column.iter_mut().enumerate() {
            let date = start.add_days((week * 7 + dow) as i32);
            if date > end {
                continue;
            }
            let ymd = date.format_ymd();
            let (keyboard, mouse) = day_lookup
                .get(ymd.as_str())
                .map_or((0, 0), |bucket| (bucket.keyboard_total, bucket.mouse_total));
            keyboard_total = keyboard_total.saturating_add(keyboard);
            mouse_total = mouse_total.saturating_add(mouse);
            *slot = Some(CalendarDayCell {
                ymd,
                month: date.month,
                day: date.day,
                keyboard,
                mouse,
            });
        }
        weeks.push(column);
    }

    let month_labels = compute_month_labels(start, &weeks);

    CalendarHeatmapSegment {
        start_ymd: start.format_ymd(),
        end_ymd: end.format_ymd(),
        keyboard_total,
        mouse_total,
        weeks,
        month_labels,
    }
}

fn compute_month_labels(
    start: LocalCalendarDate,
    weeks: &[[Option<CalendarDayCell>; 7]],
) -> Vec<Option<u8>> {
    let mut labels = vec![None; weeks.len()];
    let mut last_labeled: Option<usize> = None;

    let early_new_month = (1..=2).any(|col| {
        weeks
            .get(col)
            .is_some_and(|week| week.iter().flatten().any(|cell| cell.day == 1))
    });
    if !early_new_month && !weeks.is_empty() {
        labels[0] = Some(start.month);
        last_labeled = Some(0);
    }

    for (col, week) in weeks.iter().enumerate().skip(1) {
        if let Some(first_of_month) = week.iter().flatten().find(|cell| cell.day == 1)
            && last_labeled.is_none_or(|prev| col >= prev + 3)
        {
            labels[col] = Some(first_of_month.month);
            last_labeled = Some(col);
        }
    }

    labels
}

fn calendar_heat_level(count: u64, max_count: u64) -> u8 {
    if count == 0 || max_count == 0 {
        return 0;
    }
    let intensity = heat_intensity(count, max_count);
    if intensity <= 0.25 {
        1
    } else if intensity <= 0.50 {
        2
    } else if intensity <= 0.75 {
        3
    } else {
        4
    }
}

fn calendar_level_color(level: u8, empty_bg: Hsla, cyan: Hsla) -> Hsla {
    match level {
        0 => empty_bg,
        1 => cyan.opacity(0.24),
        2 => cyan.opacity(0.48),
        3 => cyan.opacity(0.74),
        _ => cyan,
    }
}

fn month_label_key(month: u8) -> &'static str {
    match month {
        1 => "stats.calendar.months.m1",
        2 => "stats.calendar.months.m2",
        3 => "stats.calendar.months.m3",
        4 => "stats.calendar.months.m4",
        5 => "stats.calendar.months.m5",
        6 => "stats.calendar.months.m6",
        7 => "stats.calendar.months.m7",
        8 => "stats.calendar.months.m8",
        9 => "stats.calendar.months.m9",
        10 => "stats.calendar.months.m10",
        11 => "stats.calendar.months.m11",
        _ => "stats.calendar.months.m12",
    }
}

fn weekday_label_key(dow: usize) -> Option<&'static str> {
    match dow {
        0 => Some("stats.calendar.weekdays.mon"),
        2 => Some("stats.calendar.weekdays.wed"),
        4 => Some("stats.calendar.weekdays.fri"),
        6 => Some("stats.calendar.weekdays.sun"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CalendarGridMetrics {
    cell_size: f32,
    gap: f32,
    needs_scroll: bool,
}

const CALENDAR_WEEKDAY_COL_WIDTH: f32 = 28.0;
const CALENDAR_WEEKDAY_COL_GAP: f32 = 4.0;

fn calendar_cell_metrics(card_inner_width: f32) -> CalendarGridMetrics {
    let grid_width =
        (card_inner_width - CALENDAR_WEEKDAY_COL_WIDTH - CALENDAR_WEEKDAY_COL_GAP).max(0.0);
    let gap = if grid_width >= 1000.0 {
        4.0
    } else if grid_width >= 650.0 {
        3.0
    } else {
        2.0
    };
    let raw_size = (grid_width - gap * (CALENDAR_WEEKS as f32 - 1.0)) / CALENDAR_WEEKS as f32;
    if raw_size < 9.0 {
        CalendarGridMetrics {
            cell_size: 9.0,
            gap: 2.0,
            needs_scroll: true,
        }
    } else {
        // Fill 100% of the card width with exact N×N squares (capped at 32px for ultra-wide screens).
        CalendarGridMetrics {
            cell_size: raw_size.min(32.0),
            gap,
            needs_scroll: false,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_calendar_heatmap(
    snapshot: &SettingsInputStatsSnapshot,
    selection: Option<&StatsDateSelection>,
    expanded: bool,
    measured_card_width: Option<f32>,
    viewport_width: f32,
    view: Entity<SettingsView>,
    locale: &'static str,
    tokens: Tokens,
    cx: &App,
) -> impl IntoElement {
    let anchor = LocalCalendarDate::parse_ymd(&snapshot.today)
        .unwrap_or_else(bongocat_platform::local_calendar_date);
    let (segments, max_day_total) = build_calendar_segments(anchor, &snapshot.days);
    // Sidebar (220) + border (1) + page px_4 (32) + card px_4 & border (34) = 287px fallback before first paint.
    let effective_card_width =
        measured_card_width.unwrap_or_else(|| (viewport_width - 287.0).max(320.0));
    let metrics = calendar_cell_metrics(effective_card_width);
    let cell_size = metrics.cell_size;
    let cell_gap = metrics.gap;
    let cell_radius = (cell_size * 0.20).clamp(2.0, 4.0);
    let empty_bg = cx.theme().secondary;
    let cyan = cx.theme().cyan;
    let visible_count = if expanded {
        segments.len()
    } else {
        segments.len().min(1)
    };
    let hidden_segments = segments.len().saturating_sub(1);

    let weak_for_measure = view.downgrade();
    let width_probe = gpui_kit::canvas(
        |bounds, _window, _cx| f32::from(bounds.size.width),
        move |_bounds, width, window, _cx| {
            if width > 1.0 && measured_card_width.is_none_or(|prev| (prev - width).abs() > 1.0) {
                let weak = weak_for_measure.clone();
                window.on_next_frame(move |_window, cx| {
                    let _ = weak.update(cx, |view, cx| {
                        if view
                            .input_stats_calendar_width
                            .is_none_or(|prev| (prev - width).abs() > 1.0)
                        {
                            view.input_stats_calendar_width = Some(width);
                            cx.notify();
                        }
                    });
                });
            }
        },
    )
    .w_full()
    .h_0();

    let header = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_start()
        .justify_between()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(tokens.text)
                        .child(bongocat_i18n::text(locale, "stats.calendar.title")),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(tokens.muted)
                        .child(bongocat_i18n::text(locale, "stats.calendar.subtitle")),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "stats.calendar.shift_hint")),
        );

    let mut body = div().w_full().flex().flex_col().gap_3();

    for (seg_index, segment) in segments.iter().take(visible_count).enumerate() {
        let summary_text = bongocat_i18n::format_text(
            locale,
            "stats.calendar.segment_summary",
            &[
                ("total", format_count(segment.total())),
                ("keyboard", format_count(segment.keyboard_total)),
                ("mouse", format_count(segment.mouse_total)),
            ],
        );

        let segment_header = div()
            .w_full()
            .flex()
            .flex_wrap()
            .items_baseline()
            .gap_2()
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(tokens.text)
                    .child(format!("{} – {}", segment.start_ymd, segment.end_ymd)),
            )
            .child(div().text_xs().text_color(tokens.muted).child(summary_text));

        let mut month_cells = div().flex().items_end().gap(px(cell_gap));
        for (col_idx, month) in segment.month_labels.iter().enumerate() {
            let mut slot = div()
                .w(px(cell_size))
                .flex_shrink_0()
                .h(px(15.0))
                .relative();
            if let Some(month_num) = *month {
                let mut label = div()
                    .absolute()
                    .bottom_0()
                    .whitespace_nowrap()
                    .text_xs()
                    .text_color(tokens.muted)
                    .child(bongocat_i18n::text(locale, month_label_key(month_num)));
                if col_idx + 2 >= CALENDAR_WEEKS {
                    label = label.right_0();
                } else {
                    label = label.left_0();
                }
                slot = slot.child(label);
            }
            month_cells = month_cells.child(slot);
        }

        let month_row = div()
            .flex()
            .items_end()
            .gap(px(CALENDAR_WEEKDAY_COL_GAP))
            .child(div().w(px(CALENDAR_WEEKDAY_COL_WIDTH)).flex_shrink_0())
            .child(month_cells);

        let mut rows = div().flex().flex_col().gap(px(cell_gap)).child(month_row);

        for dow in 0..7 {
            let weekday_label = weekday_label_key(dow).map(|key| bongocat_i18n::text(locale, key));
            let mut week_cells = div().flex().items_center().gap(px(cell_gap));

            for (week_idx, week) in segment.weeks.iter().enumerate() {
                if let Some(cell) = &week[dow] {
                    let total = cell.total();
                    let level = calendar_heat_level(total, max_day_total);
                    let is_selected = selection.is_some_and(|sel| sel.contains(&cell.ymd));
                    let bg = calendar_level_color(level, empty_bg, cyan);
                    let tooltip_text: SharedString = if total > 0 {
                        bongocat_i18n::format_text(
                            locale,
                            "stats.calendar.tooltip_day",
                            &[
                                ("date", cell.ymd.clone()),
                                ("total", format_count(total)),
                                ("keyboard", format_count(cell.keyboard)),
                                ("mouse", format_count(cell.mouse)),
                            ],
                        )
                        .into()
                    } else {
                        bongocat_i18n::format_text(
                            locale,
                            "stats.calendar.tooltip_empty",
                            &[("date", cell.ymd.clone())],
                        )
                        .into()
                    };
                    let date_for_click = cell.ymd.clone();
                    let view_for_click = view.clone();
                    let cell_uid = seg_index * (CALENDAR_WEEKS * 7) + week_idx * 7 + dow;

                    let square = div()
                        .id(("stats-cal-cell", cell_uid))
                        .size(px(cell_size))
                        .flex_shrink_0()
                        .rounded(px(cell_radius))
                        .bg(bg)
                        .cursor_pointer()
                        .when(is_selected, |el| el.border_1().border_color(tokens.text))
                        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                            let clicked = date_for_click.clone();
                            let extend = event.modifiers.shift;
                            view_for_click.update(cx, |view, cx| {
                                view.select_input_stats_date(clicked, extend, cx);
                            });
                        })
                        .tooltip(move |window, cx| {
                            Tooltip::new(tooltip_text.clone()).build(window, cx)
                        });
                    week_cells = week_cells.child(square);
                } else {
                    week_cells = week_cells.child(div().size(px(cell_size)).flex_shrink_0());
                }
            }

            let day_row = div()
                .flex()
                .items_center()
                .gap(px(CALENDAR_WEEKDAY_COL_GAP))
                .child(
                    div()
                        .w(px(CALENDAR_WEEKDAY_COL_WIDTH))
                        .flex_shrink_0()
                        .h(px(cell_size))
                        .flex()
                        .items_center()
                        .justify_end()
                        .text_xs()
                        .text_color(tokens.muted)
                        .when_some(weekday_label, |el, label| el.child(label)),
                )
                .child(week_cells);

            rows = rows.child(day_row);
        }

        let grid_container: AnyElement = if metrics.needs_scroll {
            div()
                .id(("stats-cal-grid", seg_index))
                .w_full()
                .overflow_x_scroll()
                .pb_1()
                .child(rows)
                .into_any_element()
        } else {
            div().w_full().child(rows).into_any_element()
        };

        body = body.child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_1()
                .child(segment_header)
                .child(grid_container),
        );
    }

    let swatch_size = cell_size.clamp(10.0, 12.0);
    let mut legend = div()
        .flex()
        .items_center()
        .gap_1()
        .text_xs()
        .text_color(tokens.muted)
        .child(bongocat_i18n::text(locale, "stats.calendar.legend_less"));
    for level in 0..=4 {
        legend = legend.child(
            div()
                .size(px(swatch_size))
                .rounded(px(2.5))
                .bg(calendar_level_color(level, empty_bg, cyan))
                .when(level == 0, |el| {
                    el.border_1().border_color(tokens.border.opacity(0.6))
                }),
        );
    }
    legend = legend.child(bongocat_i18n::text(locale, "stats.calendar.legend_more"));

    let expand_control: AnyElement = if hidden_segments > 0 {
        let toggle_handle = view;
        let label = if expanded {
            bongocat_i18n::text(locale, "stats.calendar.collapse_earlier").to_owned()
        } else {
            bongocat_i18n::format_text(
                locale,
                "stats.calendar.expand_earlier",
                &[("count", hidden_segments.to_string())],
            )
        };
        Button::new("stats-calendar-expand")
            .small()
            .ghost()
            .label(label)
            .on_click(move |_, _, cx| {
                toggle_handle.update(cx, |view, cx| {
                    view.toggle_input_stats_calendar_expanded(cx);
                });
            })
            .into_any_element()
    } else {
        div().into_any_element()
    };

    let footer = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_2()
        .child(expand_control)
        .child(legend);

    div()
        .w_full()
        .px_4()
        .py_3()
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
        .flex()
        .flex_col()
        .gap_2()
        .child(width_probe)
        .child(header)
        .child(body)
        .child(footer)
}

fn render_keyboard_heatmap(
    keys: &BTreeMap<u16, u64>,
    locale: &'static str,
    tokens: Tokens,
    cx: &App,
) -> impl IntoElement {
    let max_count = keys.values().copied().max().unwrap_or(0);
    let primary_fg = cx.theme().primary_foreground;
    let empty_bg = cx.theme().secondary;

    let header = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(tokens.text)
                .child(bongocat_i18n::text(locale, "stats.heatmap.title")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_xs()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "stats.heatmap.legend_low"))
                .child(
                    div()
                        .size(px(10.0))
                        .rounded(px(2.0))
                        .bg(empty_bg)
                        .border_1()
                        .border_color(tokens.border),
                )
                .child(
                    div()
                        .size(px(10.0))
                        .rounded(px(2.0))
                        .bg(tokens.accent.opacity(0.25)),
                )
                .child(
                    div()
                        .size(px(10.0))
                        .rounded(px(2.0))
                        .bg(tokens.accent.opacity(0.55)),
                )
                .child(
                    div()
                        .size(px(10.0))
                        .rounded(px(2.0))
                        .bg(tokens.accent.opacity(0.90)),
                )
                .child(bongocat_i18n::text(locale, "stats.heatmap.legend_high")),
        );

    let mut keyboard = div().w_full().flex().flex_col().gap_1().pt_1();

    for row in HEATMAP_ROWS {
        let mut row_div = div().w_full().flex().items_center().gap_1();
        for key in *row {
            let count = keys.get(&key.usage).copied().unwrap_or(0);
            let intensity = heat_intensity(count, max_count);
            let bg = if count == 0 {
                empty_bg
            } else {
                tokens.accent.opacity(0.16 + 0.78 * intensity)
            };
            let label_color = if intensity >= 0.58 {
                primary_fg
            } else {
                tokens.text
            };
            let count_color = if intensity >= 0.58 {
                primary_fg.opacity(0.85)
            } else {
                tokens.muted
            };

            let mut keycap = div()
                .flex_grow(key.weight)
                .flex_shrink(1.0)
                .flex_basis(px(0.0))
                .min_w(px(24.0))
                .h(px(34.0))
                .px_0p5()
                .rounded(px(5.0))
                .border_1()
                .border_color(if count > 0 {
                    tokens.accent.opacity(0.35 + 0.45 * intensity)
                } else {
                    tokens.border
                })
                .bg(bg)
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .overflow_hidden();

            keycap = keycap.child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(label_color)
                    .child(key.label),
            );
            if count > 0 {
                keycap = keycap.child(
                    div()
                        .text_xs()
                        .text_color(count_color)
                        .child(format_compact_count(count)),
                );
            }
            row_div = row_div.child(keycap);
        }
        keyboard = keyboard.child(row_div);
    }

    div()
        .w_full()
        .p_4()
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
        .flex()
        .flex_col()
        .gap_2()
        .child(header)
        .child(keyboard)
}

fn render_mouse_breakdown(
    counts: SettingsMouseButtonCounts,
    mouse_total: u64,
    locale: &'static str,
    tokens: Tokens,
) -> impl IntoElement {
    let rows = [
        ("stats.mouse.left", counts.left),
        ("stats.mouse.right", counts.right),
        ("stats.mouse.middle", counts.middle),
        ("stats.mouse.back", counts.back),
        ("stats.mouse.forward", counts.forward),
        ("stats.mouse.other", counts.other),
    ];

    let mut list = div().w_full().flex().flex_col().gap_2().pt_1();
    for (label_key, count) in rows {
        let ratio = if mouse_total > 0 {
            (count as f32 / mouse_total as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        list = list.child(breakdown_row(
            bongocat_i18n::text(locale, label_key).to_owned(),
            count,
            mouse_total,
            ratio,
            tokens,
        ));
    }

    div()
        .flex_1()
        .min_w(px(240.0))
        .p_4()
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(tokens.text)
                .child(bongocat_i18n::text(locale, "stats.mouse.title")),
        )
        .child(list)
}

fn render_top_keys(
    top_keys: &[(u16, u64)],
    keyboard_total: u64,
    locale: &'static str,
    tokens: Tokens,
) -> impl IntoElement {
    let max_count = top_keys.first().map_or(0, |&(_, count)| count);
    let mut list = div().w_full().flex().flex_col().gap_2().pt_1();

    if top_keys.is_empty() {
        list = list.child(
            div()
                .text_xs()
                .text_color(tokens.muted)
                .child(bongocat_i18n::text(locale, "stats.summary.none")),
        );
    } else {
        for (rank, &(usage, count)) in top_keys.iter().take(10).enumerate() {
            let ratio = if max_count > 0 {
                (count as f32 / max_count as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            list = list.child(breakdown_row(
                format!("{}. {}", rank + 1, hid_key_name(usage)),
                count,
                keyboard_total,
                ratio,
                tokens,
            ));
        }
    }

    div()
        .flex_1()
        .min_w(px(240.0))
        .p_4()
        .rounded(px(8.0))
        .border_1()
        .border_color(tokens.border)
        .bg(tokens.canvas)
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(tokens.text)
                .child(bongocat_i18n::text(locale, "stats.top_keys.title")),
        )
        .child(list)
}

fn breakdown_row(
    label: String,
    count: u64,
    total: u64,
    bar_ratio: f32,
    tokens: Tokens,
) -> impl IntoElement {
    let fill_percent = (bar_ratio * 100.0).clamp(0.0, 100.0);
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .text_xs()
                .child(div().font_medium().text_color(tokens.text).child(label))
                .child(div().text_color(tokens.muted).child(if total > 0 {
                    format!("{} ({})", format_count(count), format_percent(count, total))
                } else {
                    format_count(count)
                })),
        )
        .child(
            div()
                .w_full()
                .h(px(6.0))
                .rounded_full()
                .bg(tokens.border.opacity(0.65))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui_kit::relative(fill_percent / 100.0))
                        .rounded_full()
                        .bg(tokens.accent),
                ),
        )
}

fn legend_swatch(color: Hsla, label: &'static str) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(div().size(px(10.0)).rounded(px(2.0)).bg(color))
        .child(label)
}

fn aggregate_stats(
    snapshot: &SettingsInputStatsSnapshot,
    range: StatsRange,
    selection: Option<&StatsSelection>,
) -> AggregatedStats {
    let day_lookup: BTreeMap<&str, &SettingsDailyInputStats> = snapshot
        .days
        .iter()
        .map(|day| (day.date.as_str(), day))
        .collect();

    let anchor = LocalCalendarDate::parse_ymd(&snapshot.today)
        .unwrap_or_else(bongocat_platform::local_calendar_date);
    let current_hour = snapshot.current_hour.min(23);

    let chart_dates = anchor.trailing_days(range.chart_days());
    let daily_bars = chart_dates
        .into_iter()
        .map(|date| {
            let ymd = date.format_ymd();
            let short_label = format!("{:02}-{:02}", date.month, date.day);
            let (keyboard, mouse) = day_lookup
                .get(ymd.as_str())
                .map_or((0, 0), |bucket| (bucket.keyboard_total, bucket.mouse_total));
            DailyBar {
                date: ymd,
                short_label,
                keyboard,
                mouse,
            }
        })
        .collect::<Vec<_>>();

    let hourly_bars = build_hourly_bars(anchor, current_hour, range, &day_lookup);

    let mut result = AggregatedStats {
        daily_bars,
        hourly_bars,
        ..AggregatedStats::default()
    };

    match selection {
        Some(StatsSelection::Dates(date_sel)) => {
            for day in &snapshot.days {
                if date_sel.contains(&day.date) {
                    accumulate_day(&mut result, day);
                }
            }
        }
        Some(StatsSelection::Hours(hour_sel)) => {
            for day in &snapshot.days {
                for (&hour, bucket) in &day.hours {
                    if hour_sel.contains(&day.date, hour) {
                        accumulate_hour(&mut result, bucket);
                    }
                }
            }
        }
        None => match range {
            StatsRange::AllTime => {
                result.keyboard_total = snapshot.lifetime_keyboard_total;
                result.mouse_total = snapshot.lifetime_mouse_total;
                result.active_days = snapshot.days.iter().filter(|day| day.total() > 0).count();
                result.keys = snapshot.lifetime_keys.clone();
                result.mouse_buttons = snapshot.lifetime_mouse_buttons;
            }
            StatsRange::Today => {
                let today_ymd = anchor.format_ymd();
                if let Some(day) = day_lookup.get(today_ymd.as_str()) {
                    accumulate_day(&mut result, day);
                    result.active_hours = day.hours.values().filter(|h| h.total() > 0).count();
                }
            }
            StatsRange::Last24Hours => {
                let slots: Vec<(String, u8)> = result
                    .hourly_bars
                    .iter()
                    .map(|bar| (bar.date.clone(), bar.hour))
                    .collect();
                for (date, hour) in slots {
                    if let Some(bucket) = day_lookup
                        .get(date.as_str())
                        .and_then(|day| day.hours.get(&hour))
                    {
                        accumulate_hour(&mut result, bucket);
                    }
                }
            }
            StatsRange::Last7Days | StatsRange::Last30Days => {
                let span = match range {
                    StatsRange::Last7Days => 7,
                    StatsRange::Last30Days => 30,
                    StatsRange::Today | StatsRange::Last24Hours | StatsRange::AllTime => {
                        unreachable!()
                    }
                };
                for date in anchor.trailing_days(span) {
                    let ymd = date.format_ymd();
                    if let Some(day) = day_lookup.get(ymd.as_str()) {
                        accumulate_day(&mut result, day);
                    }
                }
            }
        },
    }

    let mut ranked = result
        .keys
        .iter()
        .filter(|&(_, &count)| count > 0)
        .map(|(&usage, &count)| (usage, count))
        .collect::<Vec<_>>();
    ranked.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));
    result.top_keys = ranked;
    result
}

fn build_hourly_bars(
    anchor: LocalCalendarDate,
    current_hour: u8,
    range: StatsRange,
    day_lookup: &BTreeMap<&str, &SettingsDailyInputStats>,
) -> Vec<HourlyBar> {
    let today_ymd = anchor.format_ymd();
    let mut bars = Vec::with_capacity(24);
    match range {
        StatsRange::Today => {
            let today_hours = day_lookup.get(today_ymd.as_str()).map(|day| &day.hours);
            for hour in 0..24_u8 {
                let (keyboard, mouse) = today_hours
                    .and_then(|hours| hours.get(&hour))
                    .map_or((0, 0), |bucket| (bucket.keyboard_total, bucket.mouse_total));
                bars.push(HourlyBar {
                    date: today_ymd.clone(),
                    hour,
                    keyboard,
                    mouse,
                    is_current: hour == current_hour,
                    is_future: hour > current_hour,
                });
            }
        }
        StatsRange::Last24Hours => {
            let yesterday_ymd = anchor.previous_day().format_ymd();
            let yesterday_hours = day_lookup.get(yesterday_ymd.as_str()).map(|day| &day.hours);
            let today_hours = day_lookup.get(today_ymd.as_str()).map(|day| &day.hours);
            for hour in (current_hour + 1)..24_u8 {
                let (keyboard, mouse) = yesterday_hours
                    .and_then(|hours| hours.get(&hour))
                    .map_or((0, 0), |bucket| (bucket.keyboard_total, bucket.mouse_total));
                bars.push(HourlyBar {
                    date: yesterday_ymd.clone(),
                    hour,
                    keyboard,
                    mouse,
                    is_current: false,
                    is_future: false,
                });
            }
            for hour in 0..=current_hour {
                let (keyboard, mouse) = today_hours
                    .and_then(|hours| hours.get(&hour))
                    .map_or((0, 0), |bucket| (bucket.keyboard_total, bucket.mouse_total));
                bars.push(HourlyBar {
                    date: today_ymd.clone(),
                    hour,
                    keyboard,
                    mouse,
                    is_current: hour == current_hour,
                    is_future: false,
                });
            }
        }
        StatsRange::Last7Days | StatsRange::Last30Days | StatsRange::AllTime => {}
    }
    bars
}

fn accumulate_hour(result: &mut AggregatedStats, hour: &SettingsHourlyInputStats) {
    result.keyboard_total = result.keyboard_total.saturating_add(hour.keyboard_total);
    result.mouse_total = result.mouse_total.saturating_add(hour.mouse_total);
    if hour.total() > 0 {
        result.active_hours += 1;
    }
    result.mouse_buttons.add_assign(hour.mouse_buttons);
    for (&usage, &count) in &hour.keys {
        let entry = result.keys.entry(usage).or_insert(0);
        *entry = entry.saturating_add(count);
    }
}

fn accumulate_day(result: &mut AggregatedStats, day: &SettingsDailyInputStats) {
    result.keyboard_total = result.keyboard_total.saturating_add(day.keyboard_total);
    result.mouse_total = result.mouse_total.saturating_add(day.mouse_total);
    if day.total() > 0 {
        result.active_days += 1;
    }
    result.mouse_buttons.add_assign(day.mouse_buttons);
    for (&usage, &count) in &day.keys {
        let entry = result.keys.entry(usage).or_insert(0);
        *entry = entry.saturating_add(count);
    }
}

fn heat_intensity(count: u64, max_count: u64) -> f32 {
    if count == 0 || max_count == 0 {
        return 0.0;
    }
    ((count as f32) / (max_count as f32)).sqrt().clamp(0.0, 1.0)
}

fn format_count(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().rev().enumerate() {
        if index > 0 && index % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn format_compact_count(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{:.1}M", value as f64 / 1_000_000.0)
    } else if value >= 10_000 {
        format!("{:.0}k", value as f64 / 1_000.0)
    } else if value >= 1_000 {
        format!("{:.1}k", value as f64 / 1_000.0)
    } else {
        value.to_string()
    }
}

fn format_percent(part: u64, total: u64) -> String {
    if total == 0 {
        return "0.0%".to_owned();
    }
    format!("{:.1}%", (part as f64 * 100.0) / total as f64)
}

pub(crate) fn hid_key_name(usage: u16) -> String {
    let known = match usage {
        0x04 => "A",
        0x05 => "B",
        0x06 => "C",
        0x07 => "D",
        0x08 => "E",
        0x09 => "F",
        0x0a => "G",
        0x0b => "H",
        0x0c => "I",
        0x0d => "J",
        0x0e => "K",
        0x0f => "L",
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
        0x1a => "W",
        0x1b => "X",
        0x1c => "Y",
        0x1d => "Z",
        0x1e => "1",
        0x1f => "2",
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
        0x2a => "Backspace",
        0x2b => "Tab",
        0x2c => "Space",
        0x2d => "-",
        0x2e => "=",
        0x2f => "[",
        0x30 => "]",
        0x31 => "\\",
        0x33 => ";",
        0x34 => "'",
        0x35 => "`",
        0x36 => ",",
        0x37 => ".",
        0x38 => "/",
        0x39 => "CapsLock",
        0x3a => "F1",
        0x3b => "F2",
        0x3c => "F3",
        0x3d => "F4",
        0x3e => "F5",
        0x3f => "F6",
        0x40 => "F7",
        0x41 => "F8",
        0x42 => "F9",
        0x43 => "F10",
        0x44 => "F11",
        0x45 => "F12",
        0x46 => "PrintScreen",
        0x47 => "ScrollLock",
        0x48 => "Pause",
        0x49 => "Insert",
        0x4a => "Home",
        0x4b => "PageUp",
        0x4c => "Delete",
        0x4d => "End",
        0x4e => "PageDown",
        0x4f => "Right",
        0x50 => "Left",
        0x51 => "Down",
        0x52 => "Up",
        0x53 => "NumLock",
        0x54 => "Num /",
        0x55 => "Num *",
        0x56 => "Num -",
        0x57 => "Num +",
        0x58 => "Num Enter",
        0x59 => "Num 1",
        0x5a => "Num 2",
        0x5b => "Num 3",
        0x5c => "Num 4",
        0x5d => "Num 5",
        0x5e => "Num 6",
        0x5f => "Num 7",
        0x60 => "Num 8",
        0x61 => "Num 9",
        0x62 => "Num 0",
        0x63 => "Num .",
        0xe0 => "Left Ctrl",
        0xe1 => "Left Shift",
        0xe2 => "Left Alt",
        0xe3 => "Left Win",
        0xe4 => "Right Ctrl",
        0xe5 => "Right Shift",
        0xe6 => "Right Alt",
        0xe7 => "Right Win",
        0xff03 => "Globe",
        _ => return format!("Key 0x{usage:02X}"),
    };
    known.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_stats_filters_by_range_and_selected_day() {
        let mut day1_keys = BTreeMap::new();
        day1_keys.insert(0x04, 10);
        let mut day2_keys = BTreeMap::new();
        day2_keys.insert(0x04, 5);
        day2_keys.insert(0x2c, 20);
        let mut lifetime_keys = BTreeMap::new();
        lifetime_keys.insert(0x04, 15);
        lifetime_keys.insert(0x2c, 20);

        let mut day1_hours = BTreeMap::new();
        day1_hours.insert(
            22,
            SettingsHourlyInputStats {
                keyboard_total: 10,
                mouse_total: 4,
                keys: day1_keys.clone(),
                mouse_buttons: SettingsMouseButtonCounts {
                    left: 4,
                    ..Default::default()
                },
            },
        );
        let mut day2_hours = BTreeMap::new();
        day2_hours.insert(
            8,
            SettingsHourlyInputStats {
                keyboard_total: 25,
                mouse_total: 6,
                keys: day2_keys.clone(),
                mouse_buttons: SettingsMouseButtonCounts {
                    left: 5,
                    right: 1,
                    ..Default::default()
                },
            },
        );

        let snap = SettingsInputStatsSnapshot {
            today: "2026-12-07".to_owned(),
            current_hour: 8,
            days: vec![
                SettingsDailyInputStats {
                    date: "2026-12-06".to_owned(),
                    keyboard_total: 10,
                    mouse_total: 4,
                    keys: day1_keys,
                    mouse_buttons: SettingsMouseButtonCounts {
                        left: 4,
                        ..Default::default()
                    },
                    peak_kps: 4,
                    hours: day1_hours,
                },
                SettingsDailyInputStats {
                    date: "2026-12-07".to_owned(),
                    keyboard_total: 25,
                    mouse_total: 6,
                    keys: day2_keys,
                    mouse_buttons: SettingsMouseButtonCounts {
                        left: 5,
                        right: 1,
                        ..Default::default()
                    },
                    peak_kps: 7,
                    hours: day2_hours,
                },
            ],
            lifetime_keyboard_total: 35,
            lifetime_mouse_total: 10,
            lifetime_keys,
            lifetime_mouse_buttons: SettingsMouseButtonCounts {
                left: 9,
                right: 1,
                ..Default::default()
            },
            current_kps: 3,
            current_cpm: 120,
            today_peak_kps: 7,
            lifetime_peak_kps: 7,
        };

        let today = aggregate_stats(&snap, StatsRange::Today, None);
        assert_eq!(today.keyboard_total, 25);
        assert_eq!(today.mouse_total, 6);
        assert_eq!(today.top_keys[0], (0x2c, 20));
        assert_eq!(today.hourly_bars.len(), 24);
        assert_eq!(today.hourly_bars[8].keyboard, 25);
        assert!(today.hourly_bars[8].is_current);
        assert!(today.hourly_bars[9].is_future);

        let last_24h = aggregate_stats(&snap, StatsRange::Last24Hours, None);
        assert_eq!(last_24h.hourly_bars.len(), 24);
        assert_eq!(last_24h.hourly_bars[0].date, "2026-12-06");
        assert_eq!(last_24h.hourly_bars[0].hour, 9);
        assert_eq!(last_24h.hourly_bars[23].date, "2026-12-07");
        assert_eq!(last_24h.hourly_bars[23].hour, 8);
        assert!(last_24h.hourly_bars[23].is_current);
        assert_eq!(last_24h.keyboard_total, 35);
        assert_eq!(last_24h.mouse_total, 10);
        assert_eq!(last_24h.active_hours, 2);

        let hour_sel =
            StatsSelection::Hours(StatsHourSelection::single("2026-12-06".to_owned(), 22));
        let picked_hour = aggregate_stats(&snap, StatsRange::Last24Hours, Some(&hour_sel));
        assert_eq!(picked_hour.keyboard_total, 10);
        assert_eq!(picked_hour.mouse_total, 4);
        assert_eq!(picked_hour.active_hours, 1);

        let week = aggregate_stats(&snap, StatsRange::Last7Days, None);
        assert_eq!(week.keyboard_total, 35);
        assert_eq!(week.mouse_total, 10);
        assert_eq!(week.active_days, 2);
        assert_eq!(week.daily_bars.len(), 7);

        let picked = aggregate_stats(
            &snap,
            StatsRange::Last7Days,
            Some(&StatsSelection::Dates(StatsDateSelection::single(
                "2026-12-06".to_owned(),
            ))),
        );
        assert_eq!(picked.keyboard_total, 10);
        assert_eq!(picked.mouse_total, 4);
        assert_eq!(picked.top_keys[0], (0x04, 10));

        let range_sel = StatsSelection::Dates(
            StatsDateSelection::single("2026-12-06".to_owned()).extend_to("2026-12-07".to_owned()),
        );
        let picked_range = aggregate_stats(&snap, StatsRange::AllTime, Some(&range_sel));
        assert_eq!(picked_range.keyboard_total, 35);
        assert_eq!(picked_range.mouse_total, 10);
        assert_eq!(picked_range.active_days, 2);
    }

    #[test]
    fn calendar_segments_align_53_weeks_and_expand_older_history() {
        let anchor = LocalCalendarDate::new(2026, 12, 11);
        let days = vec![
            SettingsDailyInputStats {
                date: "2025-08-01".to_owned(),
                keyboard_total: 100,
                mouse_total: 20,
                ..Default::default()
            },
            SettingsDailyInputStats {
                date: "2026-12-11".to_owned(),
                keyboard_total: 500,
                mouse_total: 50,
                ..Default::default()
            },
        ];

        let (segments, max_total) = build_calendar_segments(anchor, &days);
        assert_eq!(max_total, 550);
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].start_ymd, "2025-12-08");
        assert_eq!(segments[0].end_ymd, "2026-12-11");
        assert_eq!(segments[0].weeks.len(), CALENDAR_WEEKS);
        // 2026-12-11 is Friday (index 4); Saturday (5) and Sunday (6) are future empty slots.
        assert!(segments[0].weeks[52][4].is_some());
        assert!(segments[0].weeks[52][5].is_none());
        assert!(segments[0].weeks[52][6].is_none());
        assert_eq!(segments[0].keyboard_total, 500);
        assert_eq!(segments[0].mouse_total, 50);
        // Second segment covers the previous 53 full weeks ending Sunday 2025-12-07.
        assert_eq!(segments[1].end_ymd, "2025-12-07");
        assert_eq!(segments[1].keyboard_total, 100);
        assert_eq!(segments[1].mouse_total, 20);
        // Month labels include 12月 at col 0 and 1月 at col 3.
        assert_eq!(segments[0].month_labels[0], Some(12));
        assert_eq!(segments[0].month_labels[3], Some(1));
    }

    #[test]
    fn calendar_cell_metrics_fills_wide_cards_and_scrolls_on_narrow_cards() {
        let narrow = calendar_cell_metrics(500.0);
        assert!(narrow.needs_scroll);
        assert_eq!(narrow.cell_size, 9.0);

        let wide = calendar_cell_metrics(1300.0);
        assert!(!wide.needs_scroll);
        let occupied = CALENDAR_WEEKDAY_COL_WIDTH
            + CALENDAR_WEEKDAY_COL_GAP
            + wide.cell_size * CALENDAR_WEEKS as f32
            + wide.gap * (CALENDAR_WEEKS - 1) as f32;
        assert!((occupied - 1300.0).abs() < 0.5);
        assert!(wide.cell_size > 18.0);
    }

    #[test]
    fn formatters_render_readable_numbers() {
        assert_eq!(format_count(0), "0");
        assert_eq!(format_count(1234567), "1,234,567");
        assert_eq!(format_compact_count(950), "950");
        assert_eq!(format_compact_count(1250), "1.2k");
        assert_eq!(format_compact_count(12500), "12k");
        assert_eq!(format_percent(1, 4), "25.0%");
    }

    #[gpui_kit::test]
    fn stats_page_renders_with_data_and_switches_ranges_and_selected_day(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        struct StatsPageHarness {
            view: Entity<SettingsView>,
        }

        impl Render for StatsPageHarness {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let tokens = Tokens::from_theme(cx);
                self.view
                    .clone()
                    .update(cx, |view, cx| content(view, window, cx, tokens))
            }
        }

        cx.update(gpui_kit::init);
        let (client, _endpoint) = crate::SettingsClient::bounded(4);
        let built: Rc<RefCell<Option<Entity<SettingsView>>>> = Rc::new(RefCell::new(None));
        let capture = Rc::clone(&built);

        let mut keys = BTreeMap::new();
        keys.insert(0x04, 42);
        keys.insert(0x2c, 128);
        let mut hours = BTreeMap::new();
        hours.insert(
            9,
            SettingsHourlyInputStats {
                keyboard_total: 170,
                mouse_total: 35,
                keys: keys.clone(),
                mouse_buttons: SettingsMouseButtonCounts {
                    left: 25,
                    right: 8,
                    middle: 2,
                    ..Default::default()
                },
            },
        );
        let stats = SettingsInputStatsSnapshot {
            today: "2026-12-07".to_owned(),
            current_hour: 9,
            days: vec![SettingsDailyInputStats {
                date: "2026-12-07".to_owned(),
                keyboard_total: 170,
                mouse_total: 35,
                keys: keys.clone(),
                mouse_buttons: SettingsMouseButtonCounts {
                    left: 25,
                    right: 8,
                    middle: 2,
                    ..Default::default()
                },
                peak_kps: 8,
                hours,
            }],
            lifetime_keyboard_total: 170,
            lifetime_mouse_total: 35,
            lifetime_keys: keys,
            lifetime_mouse_buttons: SettingsMouseButtonCounts {
                left: 25,
                right: 8,
                middle: 2,
                ..Default::default()
            },
            current_kps: 5,
            current_cpm: 140,
            today_peak_kps: 8,
            lifetime_peak_kps: 8,
        };

        let (_, visual) = cx.add_window_view(move |window, cx| {
            let view = cx.new(|cx| {
                let mut view = SettingsView::new(
                    client,
                    SettingsWindowSeed {
                        language: SettingsLanguage::ChineseSimplified,
                        appearance_theme: SettingsTheme::System,
                    },
                    Rc::new(|_| {}),
                    Rc::new(|_| {}),
                    window,
                    cx,
                );
                view.input_stats = Some(stats);
                view
            });
            capture.borrow_mut().replace(view.clone());
            Root::new(cx.new(|_| StatsPageHarness { view }), window, cx)
        });

        let view = built.borrow_mut().take().expect("settings view");
        visual.run_until_parked();

        visual.update(|_, cx| {
            view.update(cx, |view, cx| {
                // Today starts in hourly mode; selecting & Shift-extending hours works.
                view.select_input_stats_hour("2026-12-07".to_owned(), 9, false, cx);
                assert_eq!(
                    view.input_stats_selection,
                    Some(StatsSelection::Hours(StatsHourSelection::single(
                        "2026-12-07".to_owned(),
                        9,
                    )))
                );
                view.select_input_stats_hour("2026-12-07".to_owned(), 7, true, cx);
                assert_eq!(
                    view.input_stats_selection,
                    Some(StatsSelection::Hours(StatsHourSelection {
                        anchor: ("2026-12-07".to_owned(), 9),
                        start: ("2026-12-07".to_owned(), 7),
                        end: ("2026-12-07".to_owned(), 9),
                    }))
                );

                // Switching to 24h clears selection and renders rolling hourly chart.
                view.set_input_stats_range(StatsRange::Last24Hours, cx);
                assert_eq!(view.input_stats_range, StatsRange::Last24Hours);
                assert_eq!(view.input_stats_selection, None);

                view.set_input_stats_range(StatsRange::Last7Days, cx);
                assert_eq!(view.input_stats_range, StatsRange::Last7Days);
                assert_eq!(view.input_stats_selection, None);

                view.select_input_stats_date("2026-12-07".to_owned(), false, cx);
                assert_eq!(
                    view.input_stats_selection,
                    Some(StatsSelection::Dates(StatsDateSelection::single(
                        "2026-12-07".to_owned()
                    )))
                );

                // Shift+click extends into a continuous range.
                view.select_input_stats_date("2026-12-05".to_owned(), true, cx);
                assert_eq!(
                    view.input_stats_selection,
                    Some(StatsSelection::Dates(StatsDateSelection {
                        anchor: "2026-12-07".to_owned(),
                        start: "2026-12-05".to_owned(),
                        end: "2026-12-07".to_owned(),
                    }))
                );

                // Clicking a single day and clicking again toggles it off.
                view.select_input_stats_date("2026-12-07".to_owned(), false, cx);
                view.select_input_stats_date("2026-12-07".to_owned(), false, cx);
                assert_eq!(view.input_stats_selection, None);

                // Switching to AllTime renders the 53-week calendar heatmap without error.
                view.set_input_stats_range(StatsRange::AllTime, cx);
                assert_eq!(view.input_stats_range, StatsRange::AllTime);
            });
        });
        visual.run_until_parked();
    }
}
