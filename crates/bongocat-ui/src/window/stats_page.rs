//! Local keyboard and mouse input statistics page:
//! summary cards, clickable daily activity bars, ANSI keyboard heatmap,
//! mouse button breakdown, and top-key ranking.

use super::*;
use bongocat_platform::LocalCalendarDate;
use gpui_kit::component::{Sizable as _, tag::Tag};
use gpui_kit::{AnyElement, assets::IconName};

/// Time window selected on the statistics page.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum StatsRange {
    #[default]
    Today,
    Last7Days,
    Last30Days,
    AllTime,
}

impl StatsRange {
    const ALL: [Self; 4] = [
        Self::Today,
        Self::Last7Days,
        Self::Last30Days,
        Self::AllTime,
    ];

    const fn id(self) -> &'static str {
        match self {
            Self::Today => "stats-range-today",
            Self::Last7Days => "stats-range-7d",
            Self::Last30Days => "stats-range-30d",
            Self::AllTime => "stats-range-all",
        }
    }

    const fn label_key(self) -> &'static str {
        match self {
            Self::Today => "stats.range.today",
            Self::Last7Days => "stats.range.last_7_days",
            Self::Last30Days => "stats.range.last_30_days",
            Self::AllTime => "stats.range.all_time",
        }
    }

    const fn chart_days(self) -> usize {
        match self {
            Self::Today | Self::Last7Days => 7,
            Self::Last30Days | Self::AllTime => 14,
        }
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
    keys: BTreeMap<u16, u64>,
    mouse_buttons: SettingsMouseButtonCounts,
    top_keys: Vec<(u16, u64)>,
    daily_bars: Vec<DailyBar>,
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
    _window: &mut Window,
    cx: &mut Context<SettingsView>,
    tokens: Tokens,
) -> AnyElement {
    let language = view.display_language();
    let locale = language.catalog_locale();
    let range = view.input_stats_range;
    let selected_date = view.input_stats_selected_date.clone();
    let reset_confirm_open = view.input_stats_reset_confirm_open;
    let stats_snapshot = view.input_stats.clone().unwrap_or_default();
    let aggregated = aggregate_stats(&stats_snapshot, range, selected_date.as_deref());
    let has_any_lifetime =
        stats_snapshot.lifetime_keyboard_total > 0 || stats_snapshot.lifetime_mouse_total > 0;
    let view_handle = cx.entity();

    let mut range_bar = div().flex().flex_wrap().items_center().gap_1();
    for option in StatsRange::ALL {
        let is_active = selected_date.is_none() && range == option;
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

    if let Some(date) = selected_date.clone() {
        let clear_handle = view_handle.clone();
        range_bar = range_bar
            .child(
                Tag::info()
                    .outline()
                    .small()
                    .child(bongocat_i18n::format_text(
                        locale,
                        "stats.selected_day.label",
                        &[("date", date)],
                    )),
            )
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
            bongocat_i18n::format_text(
                locale,
                "stats.summary.active_days",
                &[("count", aggregated.active_days.to_string())],
            ),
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

    let daily_section = render_daily_chart(
        &aggregated.daily_bars,
        selected_date.as_deref(),
        &stats_snapshot.today,
        view_handle,
        locale,
        tokens,
    );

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

fn render_daily_chart(
    bars: &[DailyBar],
    selected_date: Option<&str>,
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
        let is_selected = selected_date == Some(bar.date.as_str());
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
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                let clicked = date_for_click.clone();
                view_for_click.update(cx, |view, cx| {
                    view.toggle_input_stats_selected_date(clicked, cx);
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
    selected_date: Option<&str>,
) -> AggregatedStats {
    let day_lookup: BTreeMap<&str, &SettingsDailyInputStats> = snapshot
        .days
        .iter()
        .map(|day| (day.date.as_str(), day))
        .collect();

    let anchor = LocalCalendarDate::parse_ymd(&snapshot.today)
        .unwrap_or_else(bongocat_platform::local_calendar_date);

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

    let mut result = AggregatedStats {
        daily_bars,
        ..AggregatedStats::default()
    };

    if let Some(date) = selected_date {
        if let Some(day) = day_lookup.get(date) {
            result.keyboard_total = day.keyboard_total;
            result.mouse_total = day.mouse_total;
            result.active_days = usize::from(day.total() > 0);
            result.keys = day.keys.clone();
            result.mouse_buttons = day.mouse_buttons;
        }
    } else {
        match range {
            StatsRange::AllTime => {
                result.keyboard_total = snapshot.lifetime_keyboard_total;
                result.mouse_total = snapshot.lifetime_mouse_total;
                result.active_days = snapshot.days.iter().filter(|day| day.total() > 0).count();
                result.keys = snapshot.lifetime_keys.clone();
                result.mouse_buttons = snapshot.lifetime_mouse_buttons;
            }
            StatsRange::Today | StatsRange::Last7Days | StatsRange::Last30Days => {
                let span = match range {
                    StatsRange::Today => 1,
                    StatsRange::Last7Days => 7,
                    StatsRange::Last30Days => 30,
                    StatsRange::AllTime => unreachable!(),
                };
                for date in anchor.trailing_days(span) {
                    let ymd = date.format_ymd();
                    if let Some(day) = day_lookup.get(ymd.as_str()) {
                        result.keyboard_total =
                            result.keyboard_total.saturating_add(day.keyboard_total);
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
                }
            }
        }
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

        let snap = SettingsInputStatsSnapshot {
            today: "2026-12-07".to_owned(),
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

        let week = aggregate_stats(&snap, StatsRange::Last7Days, None);
        assert_eq!(week.keyboard_total, 35);
        assert_eq!(week.mouse_total, 10);
        assert_eq!(week.active_days, 2);
        assert_eq!(week.daily_bars.len(), 7);

        let picked = aggregate_stats(&snap, StatsRange::Last7Days, Some("2026-12-06"));
        assert_eq!(picked.keyboard_total, 10);
        assert_eq!(picked.mouse_total, 4);
        assert_eq!(picked.top_keys[0], (0x04, 10));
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
        let stats = SettingsInputStatsSnapshot {
            today: "2026-12-07".to_owned(),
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
                view.set_input_stats_range(StatsRange::Last7Days, cx);
                assert_eq!(view.input_stats_range, StatsRange::Last7Days);
                assert_eq!(view.input_stats_selected_date, None);

                view.toggle_input_stats_selected_date("2026-12-07".to_owned(), cx);
                assert_eq!(
                    view.input_stats_selected_date.as_deref(),
                    Some("2026-12-07")
                );

                view.toggle_input_stats_selected_date("2026-12-07".to_owned(), cx);
                assert_eq!(view.input_stats_selected_date, None);
            });
        });
        visual.run_until_parked();
    }
}
