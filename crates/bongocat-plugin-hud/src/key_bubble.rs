//! Right-side comic speech bubble HUD for live keyboard presses.
//!
//! Renders either a single active key/chord bubble (`Current`) or a horizontal
//! strip of recent keycap pills (`History`) into a premultiplied RGBA8
//! [`HudLayer`] anchored beside the pet on the right side of the overlay window.

use crate::paint::{Canvas, centered_text_y};
use crate::{HudFont, HudLayer, HudRect, HudViewport, MAX_HUD_DIMENSION};

/// Visual layout of the live keystroke speech bubble.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum KeyBubbleStyle {
    /// Single compact bubble displaying the active key or shortcut chord.
    #[default]
    Current,
    /// Horizontal strip of recent keycap pills inside the speech bubble.
    History,
}

/// Rasterizes live keystroke labels into a right-side speech bubble [`HudLayer`].
pub struct KeyBubbleRenderer {
    font: HudFont,
}

const BUBBLE_CORNER_RADIUS: f32 = 12.0;
const BUBBLE_BORDER_WIDTH: f32 = 1.25;
const TAIL_WIDTH: f32 = 9.0;
const TAIL_HALF_HEIGHT: f32 = 6.0;
const SHADOW_OFFSET_Y: f32 = 2.0;
const SHADOW_PAD: f32 = 3.0;
const RIGHT_MARGIN: f32 = 10.0;
const TOP_MARGIN: f32 = 10.0;
const BOTTOM_MARGIN: f32 = 10.0;
const SPEED_FONT_SIZE: f32 = 12.5;
const SPEED_PAD_X: f32 = 10.0;
const SPEED_PAD_Y: f32 = 5.0;
const SPEED_RADIUS: f32 = 9.0;
const VERTICAL_CENTER_RATIO: f32 = 0.26;
const MAX_BUBBLE_WIDTH_RATIO: f32 = 0.62;

const CURRENT_FONT_SIZE: f32 = 15.0;
const CURRENT_PAD_X: f32 = 12.0;
const CURRENT_PAD_Y: f32 = 7.0;

const HISTORY_FONT_SIZE: f32 = 13.0;
const HISTORY_OUTER_PAD_X: f32 = 8.0;
const HISTORY_OUTER_PAD_Y: f32 = 6.0;
const PILL_PAD_X: f32 = 7.0;
const PILL_PAD_Y: f32 = 3.5;
const PILL_GAP: f32 = 5.0;
const PILL_RADIUS: f32 = 6.0;
const PILL_BORDER_WIDTH: f32 = 1.0;

const BUBBLE_FILL: [f32; 4] = [0.99, 0.99, 1.0, 0.94];
const BUBBLE_BORDER: [f32; 4] = [0.35, 0.42, 0.52, 0.52];
const BUBBLE_SHADOW: [f32; 4] = [0.05, 0.08, 0.14, 0.14];
const CURRENT_TEXT_COLOR: [f32; 4] = [0.09, 0.11, 0.16, 1.0];

const OLD_PILL_FILL: [f32; 4] = [0.93, 0.95, 0.98, 0.95];
const OLD_PILL_BORDER: [f32; 4] = [0.76, 0.81, 0.88, 0.85];
const OLD_PILL_TEXT: [f32; 4] = [0.24, 0.29, 0.37, 1.0];

const NEW_PILL_FILL: [f32; 4] = [0.87, 0.95, 1.0, 0.98];
const NEW_PILL_BORDER: [f32; 4] = [0.22, 0.65, 0.92, 0.90];
const NEW_PILL_TEXT: [f32; 4] = [0.06, 0.16, 0.28, 1.0];

impl KeyBubbleRenderer {
    pub fn new(font: HudFont) -> Self {
        Self { font }
    }

    /// Rasterize the speech bubble for `viewport`.
    ///
    /// Returns [`HudLayer::empty`] when `items` is empty, `opacity <= 0.0`, or
    /// `viewport` is not usable.
    pub fn render(
        &self,
        viewport: HudViewport,
        style: KeyBubbleStyle,
        items: &[String],
        opacity: f32,
    ) -> HudLayer {
        let opacity = opacity.clamp(0.0, 1.0);
        if !viewport.is_usable() || items.is_empty() || opacity <= 0.01 {
            return HudLayer::empty();
        }
        let scale = viewport.scale;
        let logical_w = (viewport.width as f32 / scale).max(1.0);
        let logical_h = (viewport.height as f32 / scale).max(1.0);
        let max_total_w = (logical_w * MAX_BUBBLE_WIDTH_RATIO).max(80.0);

        match style {
            KeyBubbleStyle::Current => {
                let Some(label) = items.last().filter(|s| !s.is_empty()) else {
                    return HudLayer::empty();
                };
                self.render_current(viewport, logical_w, logical_h, max_total_w, label, opacity)
            }
            KeyBubbleStyle::History => {
                self.render_history(viewport, logical_w, logical_h, max_total_w, items, opacity)
            }
        }
    }

    fn render_current(
        &self,
        viewport: HudViewport,
        logical_w: f32,
        logical_h: f32,
        max_total_w: f32,
        label: &str,
        opacity: f32,
    ) -> HudLayer {
        let scale = viewport.scale;
        let text_w = self.font.measure_text(label, CURRENT_FONT_SIZE);
        let text_h = self.font.line_height(CURRENT_FONT_SIZE);
        let body_w =
            (text_w + CURRENT_PAD_X * 2.0).clamp(36.0, (max_total_w - TAIL_WIDTH).max(36.0));
        let body_h = (text_h + CURRENT_PAD_Y * 2.0).max(30.0);

        let (mut canvas, body_rect, origin_x, origin_y, width, height) =
            match begin_bubble_canvas(viewport, logical_w, logical_h, body_w, body_h, opacity) {
                Some(v) => v,
                None => return HudLayer::empty(),
            };

        let scaled_size = CURRENT_FONT_SIZE * scale;
        let scaled_text_w = self.font.measure_text(label, scaled_size);
        let text_x = body_rect.x
            + ((body_rect.width - scaled_text_w) * 0.5).max(CURRENT_PAD_X * scale * 0.5);
        let text_y = centered_text_y(&self.font, label, scaled_size, body_rect);
        canvas.draw_text(
            &self.font,
            label,
            text_x,
            text_y,
            scaled_size,
            with_alpha(CURRENT_TEXT_COLOR, opacity),
        );

        HudLayer {
            width,
            height,
            pixels: canvas.into_pixels(),
            origin_x,
            origin_y,
            window_width: viewport.width,
            window_height: viewport.height,
            targets: Vec::new(),
        }
    }

    fn render_history(
        &self,
        viewport: HudViewport,
        logical_w: f32,
        logical_h: f32,
        max_total_w: f32,
        items: &[String],
        opacity: f32,
    ) -> HudLayer {
        let scale = viewport.scale;
        let text_h = self.font.line_height(HISTORY_FONT_SIZE);
        let pill_h = (text_h + PILL_PAD_Y * 2.0).max(22.0);
        let max_body_w = (max_total_w - TAIL_WIDTH).max(60.0);

        // Select as many trailing (newest) pills as fit inside max_body_w.
        let mut chosen: Vec<(&str, f32)> = Vec::new();
        let mut content_w = 0.0_f32;
        for label in items.iter().rev() {
            if label.is_empty() {
                continue;
            }
            let pill_w =
                (self.font.measure_text(label, HISTORY_FONT_SIZE) + PILL_PAD_X * 2.0).max(24.0);
            let next_w = if chosen.is_empty() {
                pill_w
            } else {
                content_w + PILL_GAP + pill_w
            };
            if !chosen.is_empty() && next_w + HISTORY_OUTER_PAD_X * 2.0 > max_body_w {
                break;
            }
            content_w = next_w;
            chosen.push((label.as_str(), pill_w));
        }
        if chosen.is_empty() {
            return HudLayer::empty();
        }
        chosen.reverse();

        let body_w = (content_w + HISTORY_OUTER_PAD_X * 2.0).min(max_body_w);
        let body_h = pill_h + HISTORY_OUTER_PAD_Y * 2.0;

        let (mut canvas, body_rect, origin_x, origin_y, width, height) =
            match begin_bubble_canvas(viewport, logical_w, logical_h, body_w, body_h, opacity) {
                Some(v) => v,
                None => return HudLayer::empty(),
            };

        let scaled_size = HISTORY_FONT_SIZE * scale;
        let scaled_pill_h = pill_h * scale;
        let pill_y = body_rect.y + (body_rect.height - scaled_pill_h) * 0.5;
        let mut cursor_x = body_rect.x + HISTORY_OUTER_PAD_X * scale;
        let last_index = chosen.len() - 1;

        for (index, (label, logical_pill_w)) in chosen.iter().enumerate() {
            let is_newest = index == last_index;
            let pill_rect = HudRect::new(cursor_x, pill_y, logical_pill_w * scale, scaled_pill_h);
            let fill = with_alpha(
                if is_newest {
                    NEW_PILL_FILL
                } else {
                    OLD_PILL_FILL
                },
                opacity,
            );
            let border = with_alpha(
                if is_newest {
                    NEW_PILL_BORDER
                } else {
                    OLD_PILL_BORDER
                },
                opacity,
            );
            let text_color = with_alpha(
                if is_newest {
                    NEW_PILL_TEXT
                } else {
                    OLD_PILL_TEXT
                },
                opacity,
            );

            canvas.fill_rounded_rect(pill_rect, PILL_RADIUS * scale, fill);
            canvas.stroke_rounded_rect(
                pill_rect,
                PILL_RADIUS * scale,
                border,
                (PILL_BORDER_WIDTH * scale).max(1.0),
            );
            let measured = self.font.measure_text(label, scaled_size);
            let tx = pill_rect.x + ((pill_rect.width - measured) * 0.5).max(2.0);
            let ty = centered_text_y(&self.font, label, scaled_size, pill_rect);
            canvas.draw_text(&self.font, label, tx, ty, scaled_size, text_color);

            cursor_x += pill_rect.width + PILL_GAP * scale;
        }

        HudLayer {
            width,
            height,
            pixels: canvas.into_pixels(),
            origin_x,
            origin_y,
            window_width: viewport.width,
            window_height: viewport.height,
            targets: Vec::new(),
        }
    }

    /// Rasterize a compact live typing speed badge (`KPS / CPM / Max`) in the
    /// bottom-right corner of the overlay window.
    pub fn render_speed_badge(
        &self,
        viewport: HudViewport,
        kps: u32,
        cpm: u32,
        peak_kps: u32,
    ) -> HudLayer {
        if !viewport.is_usable() {
            return HudLayer::empty();
        }
        let scale = viewport.scale;
        let logical_w = (viewport.width as f32 / scale).max(1.0);
        let logical_h = (viewport.height as f32 / scale).max(1.0);
        let max_badge_w = (logical_w - RIGHT_MARGIN * 2.0).max(60.0);

        let full_label = if peak_kps > 0 {
            format!("{kps} KPS · {cpm} CPM · Max {peak_kps}")
        } else {
            format!("{kps} KPS · {cpm} CPM")
        };
        let compact_label = format!("{kps} KPS · {cpm} CPM");
        let label = if self.font.measure_text(&full_label, SPEED_FONT_SIZE) + SPEED_PAD_X * 2.0
            <= max_badge_w
        {
            full_label
        } else {
            compact_label
        };

        let text_w = self.font.measure_text(&label, SPEED_FONT_SIZE);
        let text_h = self.font.line_height(SPEED_FONT_SIZE);
        let badge_w = (text_w + SPEED_PAD_X * 2.0).clamp(56.0, max_badge_w);
        let badge_h = (text_h + SPEED_PAD_Y * 2.0).max(24.0);

        let total_logical_w = badge_w + SHADOW_PAD * 2.0;
        let total_logical_h = badge_h + SHADOW_OFFSET_Y + SHADOW_PAD * 2.0;
        let width = (total_logical_w * scale).ceil().max(1.0) as u32;
        let height = (total_logical_h * scale).ceil().max(1.0) as u32;
        if width > MAX_HUD_DIMENSION || height > MAX_HUD_DIMENSION {
            return HudLayer::empty();
        }

        let logical_x = (logical_w - RIGHT_MARGIN - total_logical_w).max(4.0);
        let logical_y = (logical_h - BOTTOM_MARGIN - total_logical_h).max(TOP_MARGIN);
        let origin_x = (logical_x * scale)
            .floor()
            .clamp(0.0, viewport.width.saturating_sub(1) as f32);
        let origin_y = (logical_y * scale)
            .floor()
            .clamp(0.0, viewport.height.saturating_sub(1) as f32);

        let rect = HudRect::new(
            SHADOW_PAD * scale,
            SHADOW_PAD * scale,
            badge_w * scale,
            badge_h * scale,
        );
        let shadow_rect = HudRect::new(
            rect.x,
            rect.y + SHADOW_OFFSET_Y * scale,
            rect.width,
            rect.height,
        );
        let radius = (SPEED_RADIUS * scale).min(rect.height * 0.5);
        let active = kps > 0;
        let fill = if active {
            [0.95, 0.98, 1.0, 0.94]
        } else {
            [0.99, 0.99, 1.0, 0.86]
        };
        let border = if active {
            [0.22, 0.65, 0.92, 0.88]
        } else {
            [0.35, 0.42, 0.52, 0.45]
        };
        let text_color = if active { NEW_PILL_TEXT } else { OLD_PILL_TEXT };

        let mut canvas = Canvas::new(width, height);
        canvas.fill_rounded_rect(shadow_rect, radius, BUBBLE_SHADOW);
        canvas.fill_rounded_rect(rect, radius, fill);
        canvas.stroke_rounded_rect(rect, radius, border, (1.1 * scale).max(1.0));

        let scaled_size = SPEED_FONT_SIZE * scale;
        let scaled_text_w = self.font.measure_text(&label, scaled_size);
        let tx = rect.x + ((rect.width - scaled_text_w) * 0.5).max(SPEED_PAD_X * scale * 0.4);
        let ty = centered_text_y(&self.font, &label, scaled_size, rect);
        canvas.draw_text(&self.font, &label, tx, ty, scaled_size, text_color);

        HudLayer {
            width,
            height,
            pixels: canvas.into_pixels(),
            origin_x,
            origin_y,
            window_width: viewport.width,
            window_height: viewport.height,
            targets: Vec::new(),
        }
    }
}

fn begin_bubble_canvas(
    viewport: HudViewport,
    logical_w: f32,
    logical_h: f32,
    body_w: f32,
    body_h: f32,
    opacity: f32,
) -> Option<(Canvas, HudRect, f32, f32, u32, u32)> {
    let scale = viewport.scale;
    let total_logical_w = TAIL_WIDTH + body_w + SHADOW_PAD * 2.0;
    let total_logical_h = body_h + SHADOW_OFFSET_Y + SHADOW_PAD * 2.0;

    let width = (total_logical_w * scale).ceil().max(1.0) as u32;
    let height = (total_logical_h * scale).ceil().max(1.0) as u32;
    if width > MAX_HUD_DIMENSION || height > MAX_HUD_DIMENSION {
        return None;
    }

    let logical_x = (logical_w - RIGHT_MARGIN - total_logical_w).max(4.0);
    let logical_y = (logical_h * VERTICAL_CENTER_RATIO - total_logical_h * 0.5).clamp(
        TOP_MARGIN,
        (logical_h - total_logical_h - TOP_MARGIN).max(TOP_MARGIN),
    );

    let origin_x = (logical_x * scale)
        .floor()
        .clamp(0.0, (viewport.width.saturating_sub(1)) as f32);
    let origin_y = (logical_y * scale)
        .floor()
        .clamp(0.0, (viewport.height.saturating_sub(1)) as f32);

    let body_rect = HudRect::new(
        (SHADOW_PAD + TAIL_WIDTH) * scale,
        SHADOW_PAD * scale,
        body_w * scale,
        body_h * scale,
    );
    let tail_tip_x = SHADOW_PAD * scale;
    let tail_center_y = body_rect.y + body_rect.height * 0.5;
    let tail_half_h = (TAIL_HALF_HEIGHT * scale).min(body_rect.height * 0.34);
    let radius = (BUBBLE_CORNER_RADIUS * scale).min(body_rect.height * 0.5);
    let border_w = (BUBBLE_BORDER_WIDTH * scale).max(1.0);
    let shadow_dy = SHADOW_OFFSET_Y * scale;

    let mut canvas = Canvas::new(width, height);
    let fill = with_alpha(BUBBLE_FILL, opacity);
    let border = with_alpha(BUBBLE_BORDER, opacity);
    let shadow = with_alpha(BUBBLE_SHADOW, opacity);

    for py in 0..height {
        let y = py as f32 + 0.5;
        for px in 0..width {
            let x = px as f32 + 0.5;
            // Subtle drop shadow shifted downward.
            let shadow_dist = sd_speech_bubble(
                x,
                y - shadow_dy,
                body_rect,
                radius,
                tail_tip_x,
                tail_center_y,
                tail_half_h,
            );
            if shadow_dist < 2.0 * scale {
                let s_cov = (1.0 - (shadow_dist / (2.0 * scale)).clamp(0.0, 1.0)).powi(2);
                if s_cov > 0.004 {
                    canvas.blend(i64::from(px), i64::from(py), with_alpha(shadow, s_cov));
                }
            }

            let d = sd_speech_bubble(
                x,
                y,
                body_rect,
                radius,
                tail_tip_x,
                tail_center_y,
                tail_half_h,
            );
            if d < 0.75 {
                let fill_cov = (0.5 - d).clamp(0.0, 1.0);
                if fill_cov > 0.0 {
                    canvas.blend(i64::from(px), i64::from(py), with_alpha(fill, fill_cov));
                }
                let inner_d = d + border_w;
                let border_cov = (fill_cov - (0.5 - inner_d).clamp(0.0, 1.0)).clamp(0.0, 1.0);
                if border_cov > 0.0 {
                    canvas.blend(i64::from(px), i64::from(py), with_alpha(border, border_cov));
                }
            }
        }
    }

    Some((canvas, body_rect, origin_x, origin_y, width, height))
}

fn with_alpha(mut color: [f32; 4], factor: f32) -> [f32; 4] {
    color[3] = (color[3] * factor).clamp(0.0, 1.0);
    color
}

/// Signed distance to a rounded rectangle unioned with a left-pointing triangle tail.
fn sd_speech_bubble(
    px: f32,
    py: f32,
    body: HudRect,
    radius: f32,
    tail_tip_x: f32,
    tail_center_y: f32,
    tail_half_h: f32,
) -> f32 {
    let d_rect = sd_rounded_rect(px, py, body, radius);
    // Overlap the triangle base slightly into the body so the SDF union has no seam.
    let base_x = body.x + 2.0;
    let d_tail = sd_triangle(
        px,
        py,
        (tail_tip_x, tail_center_y),
        (base_x, tail_center_y - tail_half_h),
        (base_x, tail_center_y + tail_half_h),
    );
    d_rect.min(d_tail)
}

fn sd_rounded_rect(px: f32, py: f32, rect: HudRect, radius: f32) -> f32 {
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    let hx = (rect.width * 0.5 - radius).max(0.0);
    let hy = (rect.height * 0.5 - radius).max(0.0);
    let qx = (px - cx).abs() - hx;
    let qy = (py - cy).abs() - hy;
    let out = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    out + inside - radius
}

fn sd_triangle(px: f32, py: f32, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32)) -> f32 {
    let e0 = (p1.0 - p0.0, p1.1 - p0.1);
    let e1 = (p2.0 - p1.0, p2.1 - p1.1);
    let e2 = (p0.0 - p2.0, p0.1 - p2.1);

    let v0 = (px - p0.0, py - p0.1);
    let v1 = (px - p1.0, py - p1.1);
    let v2 = (px - p2.0, py - p2.1);

    let pq0 = sub(
        v0,
        mul(e0, (dot(v0, e0) / dot(e0, e0).max(1e-6)).clamp(0.0, 1.0)),
    );
    let pq1 = sub(
        v1,
        mul(e1, (dot(v1, e1) / dot(e1, e1).max(1e-6)).clamp(0.0, 1.0)),
    );
    let pq2 = sub(
        v2,
        mul(e2, (dot(v2, e2) / dot(e2, e2).max(1e-6)).clamp(0.0, 1.0)),
    );

    let s = (e0.0 * e2.1 - e0.1 * e2.0).signum();
    let d0 = (dot(pq0, pq0), s * (v0.0 * e0.1 - v0.1 * e0.0));
    let d1 = (dot(pq1, pq1), s * (v1.0 * e1.1 - v1.1 * e1.0));
    let d2 = (dot(pq2, pq2), s * (v2.0 * e2.1 - v2.1 * e2.0));
    let min_dist_sq = d0.0.min(d1.0).min(d2.0);
    let min_sign = d0.1.min(d1.1).min(d2.1);
    -min_dist_sq.sqrt() * min_sign.signum()
}

fn dot(a: (f32, f32), b: (f32, f32)) -> f32 {
    a.0 * b.0 + a.1 * b.1
}

fn sub(a: (f32, f32), b: (f32, f32)) -> (f32, f32) {
    (a.0 - b.0, a.1 - b.1)
}

fn mul(a: (f32, f32), s: f32) -> (f32, f32) {
    (a.0 * s, a.1 * s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load_platform_font;

    #[test]
    fn renders_current_and_history_speech_bubbles() {
        let Ok(font) = load_platform_font() else {
            return;
        };
        let renderer = KeyBubbleRenderer::new(font);
        let viewport = HudViewport::new(800, 600, 1.0);

        let empty = renderer.render(viewport, KeyBubbleStyle::Current, &[], 1.0);
        assert!(empty.is_empty());

        let current = renderer.render(
            viewport,
            KeyBubbleStyle::Current,
            &["Ctrl + S".to_owned()],
            1.0,
        );
        assert!(!current.is_empty());
        assert!(current.origin_x > 400.0, "bubble sits on the right side");
        assert!(current.pixels.iter().skip(3).step_by(4).any(|&a| a > 0));

        let history = renderer.render(
            viewport,
            KeyBubbleStyle::History,
            &["Ctrl+C".to_owned(), "Ctrl+V".to_owned(), "Enter".to_owned()],
            0.85,
        );
        assert!(!history.is_empty());
        assert!(history.width > current.width);

        let speed = renderer.render_speed_badge(viewport, 5, 142, 9);
        assert!(!speed.is_empty());
        assert!(speed.origin_x > 400.0, "speed badge sits on the right side");
        assert!(speed.origin_y > 400.0, "speed badge sits near the bottom");
    }
}
