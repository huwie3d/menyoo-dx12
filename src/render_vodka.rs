//! Vodka Glass menu renderer — written from scratch.
//!
//! One DA, no themes, no legacy colour derivation: liquid glass black &
//! white, translucent black panel, white text, a single orange accent,
//! dense reduced text, two-line rows (label + description), white
//! selection with an orange left bar, hairline separators.
//!
//! This module replaces the old `draw_menu_panel_modern` path entirely.
//! It reuses only the canvas/text primitives, the shared `MenuMetrics`
//! geometry (so mouse hit-testing stays 1:1), `MenuItem` data, the
//! header search button and the preview card.

use std::time::Instant;

use crate::config::{MenuFont, Rgba};
use crate::menu::{ItemRight, MENU_MAXOP, MenuItem, MenyooState, compute_scroll_window, resolve_effective_op};
use super::{
    CANVAS_H, ICON_SZ, MenyooRenderer, compute_modern_footer_layout, compute_right_control_max_w,
    detect_menu_icon, fit_text_ellipsis, fit_text_preserving_bracket_suffix,
    menu_panel_metrics_for_width, state_use_playstation_glyphs, wrap_text_max_lines,
};

// ---------------------------------------------------------------- palette

const ORANGE: Rgba = Rgba::new(255, 106, 0, 255);
const PANEL: Rgba = Rgba::new(8, 8, 10, 168);
const PANEL_EDGE: Rgba = Rgba::new(255, 255, 255, 70);
const TEXT: Rgba = Rgba::new(245, 245, 247, 255);
const TEXT_MUTED: Rgba = Rgba::new(245, 245, 247, 150);
const SELECTION: Rgba = Rgba::new(255, 255, 255, 242);
const SELECTION_TEXT: Rgba = Rgba::new(8, 8, 10, 255);
const SELECTION_MUTED: Rgba = Rgba::new(8, 8, 10, 165);
const HAIRLINE: Rgba = Rgba::new(255, 255, 255, 42);
const PILL_DARK: Rgba = Rgba::new(255, 255, 255, 20);
const PILL_LIGHT: Rgba = Rgba::new(8, 8, 10, 24);

const RADIUS: f32 = 14.0;
const PAD_X: i32 = 22;

// ----------------------------------------------------------------- layout

struct Layout {
    x: i32,
    w: i32,
    header_y: i32,
    banner_h: i32,
    list_y: i32,
    row_h: i32,
    footer_y: i32,
    footer_h: i32,
    card_h: i32,
    font_label: i32,
    font_value: i32,
    font_tag: i32,
    font_break: i32,
}

impl MenyooRenderer {
    /// Entry point, called from `draw_menu_panel` when modern UI is on.
    pub(super) fn draw_menu_panel_vodka(
        &mut self,
        state: &MenyooState,
        items: &[MenuItem],
        _phase: f32,
        now: Instant,
    ) {
        let cfg = &state.cfg;
        let total = items.len();
        let visible = total.min(MENU_MAXOP);
        let m = menu_panel_metrics_for_width(cfg, visible, false, self.canvas.logical_w());
        let lay = Layout {
            x: m.menu_x,
            w: m.menu_w,
            header_y: m.header_y,
            banner_h: m.banner_h,
            list_y: m.list_y,
            row_h: m.row_h,
            footer_y: m.footer_y,
            footer_h: m.footer_h,
            card_h: m.card_h,
            font_label: m.font_opt_arial_px,
            font_value: m.font_val_px,
            font_tag: m.font_tag_px,
            font_break: m.font_break_modern_px,
        };

        self.vodka_card(&lay);
        self.vodka_header(state, &lay, visible, now);

        let eff_op = resolve_effective_op(items, state.current_op);
        let (start, end) = compute_scroll_window(total, eff_op);
        let mut selected: Option<&MenuItem> = None;
        let mut selected_y = lay.list_y;
        for (vis, idx) in (start..end).enumerate() {
            let item = &items[idx];
            let ry = lay.list_y + vis as i32 * lay.row_h;
            if idx == eff_op && !item.is_break {
                selected = Some(item);
                selected_y = ry;
            }
            self.vodka_row(state, &lay, item, ry, idx == eff_op);
        }

        self.vodka_footer(state, &lay, eff_op, total);
        if cfg.show_description_bar {
            if let Some(sel) = selected {
                self.vodka_description(&lay, sel);
            }
        }
        self.vodka_preview(state, &lay, selected, selected_y);
    }

    // ------------------------------------------------------------- chrome

    fn vodka_card(&mut self, lay: &Layout) {
        self.canvas
            .draw_soft_shadow(lay.x, lay.header_y, lay.w, lay.card_h, RADIUS, 0, 10, 18.0, 140);
        self.canvas
            .fill_rounded_rect(lay.x, lay.header_y, lay.w, lay.card_h, RADIUS, PANEL);
        // Top glass highlight.
        self.canvas.fill_rect(
            lay.x + 24,
            lay.header_y + 1,
            lay.w - 48,
            1,
            Rgba::new(255, 255, 255, 90),
        );
        self.canvas.stroke_rounded_rect(
            lay.x,
            lay.header_y,
            lay.w,
            lay.card_h,
            RADIUS,
            RADIUS,
            RADIUS,
            RADIUS,
            1.0,
            PANEL_EDGE,
        );
    }

    fn vodka_header(&mut self, state: &MenyooState, lay: &Layout, visible: usize, now: Instant) {
        let x = lay.x + PAD_X;
        // Orange logo square + wordmark, like the Vodka overlay.
        self.canvas
            .fill_rounded_rect(x, lay.header_y + 14, 20, 20, 4.0, ORANGE);
        self.text.draw(
            &mut self.canvas,
            "M",
            x + 5,
            lay.header_y + 16,
            MenuFont::Arial,
            14,
            true,
            SELECTION_TEXT,
            None,
        );
        self.text.draw(
            &mut self.canvas,
            "M E N Y O O",
            x + 28,
            lay.header_y + 16,
            MenuFont::Arial,
            15,
            true,
            TEXT,
            None,
        );

        // Version, muted, top right like the Vodka overlay.
        self.text.draw(
            &mut self.canvas,
            "0.8.0",
            lay.x + lay.w - 86,
            lay.header_y + 17,
            MenuFont::Arial,
            12,
            false,
            TEXT_MUTED,
            None,
        );

        // Title, reduced and dense, left aligned.
        let (search_bx, _, _, _) = state.header_search_button_rect_for(visible);
        let raw_title = state.current_title();
        let title = crate::i18n::tr(&raw_title);
        let title = fit_text_ellipsis(
            &mut self.text,
            &title,
            MenuFont::Arial,
            19,
            true,
            (lay.w - PAD_X * 2).max(80),
        );
        self.text.draw(
            &mut self.canvas,
            &title,
            x,
            lay.header_y + 44,
            MenuFont::Arial,
            19,
            true,
            TEXT,
            None,
        );

        // Breadcrumb: small muted text right-aligned on the title line,
        // like "Leonida" beside the title in the validated preview.
        if let Some(crumb) = state.breadcrumb_trail() {
            let crumb = fit_text_ellipsis(
                &mut self.text,
                &crumb,
                MenuFont::Arial,
                11,
                false,
                120,
            );
            let (cw, _) = self.text.measure(&crumb, MenuFont::Arial, 11, false);
            self.text.draw(
                &mut self.canvas,
                &crumb,
                lay.x + lay.w - PAD_X - cw,
                lay.header_y + 48,
                MenuFont::Arial,
                11,
                false,
                TEXT_MUTED,
                None,
            );
        }
        let _ = search_bx;

        // Orange frametime line under the header.
        self.canvas.fill_rect(
            x,
            lay.header_y + lay.banner_h - 2,
            lay.w - PAD_X * 2,
            2,
            ORANGE,
        );

        self.draw_header_search_button(
            state,
            visible,
            lay.x,
            lay.w,
            lay.header_y,
            lay.banner_h,
            ORANGE,
            true,
            now,
        );
    }

    // --------------------------------------------------------------- rows

    fn vodka_row(&mut self, state: &MenyooState, lay: &Layout, item: &MenuItem, ry: i32, is_sel: bool) {
        if item.is_break {
            self.vodka_break(lay, item, ry);
            return;
        }
        let sel = is_sel;
        if sel {
            let px = lay.x + 8;
            let py = ry + 2;
            let pw = lay.w - 16;
            let ph = lay.row_h - 4;
            self.canvas.fill_rounded_rect(px, py, pw, ph, 8.0, SELECTION);
            // Orange signature bar on the selection's left edge.
            self.canvas
                .fill_rounded_rect(px, py, 5, ph, 2.0, ORANGE);
        }

        let text_col = if sel { SELECTION_TEXT } else { TEXT };
        let muted_col = if sel { SELECTION_MUTED } else { TEXT_MUTED };
        let right_edge = lay.x + lay.w - 16;
        let cy = ry as f32 + lay.row_h as f32 * 0.5;

        let icon = detect_menu_icon(item, state.current_sub);
        let span_left = if icon.is_some() { lay.x + 44 } else { lay.x + PAD_X };

        let label_tr = crate::i18n::tr(&item.label);
        let (raw_label_w, _) = self.text.measure(&label_tr, MenuFont::Arial, lay.font_label, true);
        let max_right_w =
            compute_right_control_max_w(lay.w, span_left, right_edge, raw_label_w, 10);
        let (right_reserved, right_fitted) = self.vodka_right_reserve(lay, item, sel, max_right_w);

        let span_right = (right_edge - right_reserved - 6).max(span_left + 60);
        let max_label_w = (span_right - span_left).max(60);
        let label = if item.fav_idx.is_some() {
            fit_text_preserving_bracket_suffix(
                &mut self.text,
                &label_tr,
                MenuFont::Arial,
                lay.font_label,
                true,
                max_label_w,
            )
        } else {
            fit_text_ellipsis(
                &mut self.text,
                &label_tr,
                MenuFont::Arial,
                lay.font_label,
                true,
                max_label_w,
            )
        };

        if let Some(icon) = icon {
            let size = ((ICON_SZ as f32) * self.canvas.dpi_scale).round() as usize;
            let mask = self.icons.resolve(&state.stuff_dir, icon, size);
            self.canvas
                .blit_alpha_mask(lay.x + 26, ry + lay.row_h / 2, size, mask, text_col);
        }

        // Two-line row: label on top, muted description underneath.
        let desc = crate::i18n::tr(&item.description);
        let has_desc = !desc.trim().is_empty();
        let (_, lh) = self.text.measure(&label, MenuFont::Arial, lay.font_label, true);
        let label_y = if has_desc { ry + 5 } else { ry + (lay.row_h - lh) / 2 };
        self.text.draw(
            &mut self.canvas,
            &label,
            span_left,
            label_y,
            MenuFont::Arial,
            lay.font_label,
            true,
            text_col,
            None,
        );
        if has_desc {
            let sub_px = (lay.font_label - 4).max(10);
            let sub = fit_text_ellipsis(
                &mut self.text,
                &desc,
                MenuFont::Arial,
                sub_px,
                false,
                max_label_w,
            );
            self.text.draw(
                &mut self.canvas,
                &sub,
                span_left,
                ry + lay.row_h - sub_px - 7,
                MenuFont::Arial,
                sub_px,
                false,
                muted_col,
                None,
            );
        }

        // Hairline separator.
        self.canvas
            .fill_rect(lay.x + PAD_X, ry + lay.row_h - 1, lay.w - PAD_X * 2, 1, HAIRLINE);

        self.vodka_right(lay, item, sel, ry, cy, right_edge, text_col, muted_col, right_fitted);
    }

    fn vodka_break(&mut self, lay: &Layout, item: &MenuItem, ry: i32) {
        let full = crate::i18n::tr(&item.label);
        let stripped = full.trim().trim_matches('-').trim();
        let show_raw = if stripped.is_empty() { full.trim() } else { stripped };
        let mut px = lay.font_break;
        let (mut bw, mut bh) = self.text.measure(show_raw, MenuFont::Caps, px, true);
        while bw > lay.w - 44 && px > 10 {
            px -= 1;
            let (nw, nh) = self.text.measure(show_raw, MenuFont::Caps, px, true);
            bw = nw;
            bh = nh;
        }
        let show = fit_text_ellipsis(&mut self.text, show_raw, MenuFont::Caps, px, true, lay.w - 44);
        let (bw, bh) = self.text.measure(&show, MenuFont::Caps, px, true);
        let _ = (bw, bh);
        let bx = lay.x + PAD_X;
        let mid_y = ry + lay.row_h / 2;
        self.text.draw(
            &mut self.canvas,
            &show,
            bx,
            ry + (lay.row_h - bh) / 2,
            MenuFont::Caps,
            px,
            true,
            ORANGE,
            None,
        );
        let line_x = bx + bw + 10;
        let line_w = (lay.x + lay.w - PAD_X - line_x).max(0);
        if line_w > 4 {
            self.canvas
                .fill_rect(line_x, mid_y, line_w, 1, Rgba::new(255, 106, 0, 120));
        }
    }

    fn vodka_right_reserve(
        &mut self,
        lay: &Layout,
        item: &MenuItem,
        sel: bool,
        max_right_w: i32,
    ) -> (i32, Option<String>) {
        match &item.right {
            ItemRight::None => (0, None),
            ItemRight::SubmenuArrow => (20, None),
            ItemRight::ToggleGlobe(_) => (32, None),
            ItemRight::Tick(_) => (26, None),
            ItemRight::Slider { text, adjustable } => {
                let tr = crate::i18n::tr(text);
                let pad = if sel && *adjustable { 36 } else { 22 };
                let fitted = fit_text_ellipsis(
                    &mut self.text,
                    &tr,
                    MenuFont::Arial,
                    lay.font_value,
                    sel,
                    (max_right_w - pad).max(40),
                );
                let (vw, _) = self.text.measure(&fitted, MenuFont::Arial, lay.font_value, sel);
                (vw + pad, Some(fitted))
            }
            ItemRight::Tag(tag) => {
                let tr = crate::i18n::tr(tag);
                let fitted = fit_text_ellipsis(
                    &mut self.text,
                    &tr,
                    MenuFont::Arial,
                    lay.font_tag,
                    true,
                    (max_right_w - 22).max(40),
                );
                let (vw, _) = self.text.measure(&fitted, MenuFont::Arial, lay.font_tag, true);
                (vw + 22, Some(fitted))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn vodka_right(
        &mut self,
        lay: &Layout,
        item: &MenuItem,
        sel: bool,
        ry: i32,
        cy: f32,
        right_edge: i32,
        text_col: Rgba,
        muted_col: Rgba,
        fitted: Option<String>,
    ) {
        match &item.right {
            ItemRight::None => {}
            ItemRight::SubmenuArrow => {
                self.canvas.draw_chevron((right_edge - 9) as f32, cy + 0.5, 4.4, 3, text_col);
            }
            ItemRight::ToggleGlobe(on) => {
                self.canvas
                    .draw_modern_toggle((right_edge - 10) as f32, cy, *on, sel);
            }
            ItemRight::Tick(active) => {
                if *active {
                    self.canvas.draw_tick((right_edge - 10) as f32, cy, 8.5, ORANGE);
                }
            }
            ItemRight::Slider { text, adjustable } => {
                let shown = fitted.as_deref().unwrap_or(text.as_str());
                let (vw, vh) = self.text.measure(shown, MenuFont::Arial, lay.font_value, sel);
                let vy = ry + (lay.row_h - vh) / 2;
                if sel && *adjustable {
                    let vx = right_edge - vw - 16;
                    self.canvas.draw_chevron((vx - 9) as f32, cy, 4.8, 2, text_col);
                    self.text.draw(
                        &mut self.canvas,
                        shown,
                        vx,
                        vy,
                        MenuFont::Arial,
                        lay.font_value,
                        true,
                        text_col,
                        None,
                    );
                    self.canvas.draw_chevron((right_edge - 5) as f32, cy, 4.8, 3, text_col);
                } else {
                    self.vodka_pill(lay, ry, right_edge, shown, lay.font_value, sel, text_col);
                }
            }
            ItemRight::Tag(tag) => {
                let shown = fitted.as_deref().unwrap_or(tag.as_str());
                self.vodka_pill(lay, ry, right_edge, shown, lay.font_tag, sel, text_col);
            }
        }
        let _ = muted_col;
    }

    fn vodka_pill(
        &mut self,
        lay: &Layout,
        ry: i32,
        right_edge: i32,
        shown: &str,
        px: i32,
        sel: bool,
        text_col: Rgba,
    ) {
        let (vw, vh) = self.text.measure(shown, MenuFont::Arial, px, sel);
        let pill_w = vw + 14;
        let pill_h = (vh + 6).max(20);
        let px0 = right_edge - pill_w;
        let py = ry + (lay.row_h - pill_h) / 2;
        self.canvas.fill_rounded_rect(
            px0,
            py,
            pill_w,
            pill_h,
            6.0,
            if sel { PILL_LIGHT } else { PILL_DARK },
        );
        self.text.draw(
            &mut self.canvas,
            shown,
            px0 + 7,
            ry + (lay.row_h - vh) / 2,
            MenuFont::Arial,
            px,
            sel,
            text_col,
            None,
        );
    }

    // ------------------------------------------------------------- footer

    fn vodka_footer(&mut self, state: &MenyooState, lay: &Layout, eff_op: usize, total: usize) {
        self.canvas.fill_rect(
            lay.x + PAD_X,
            lay.footer_y,
            lay.w - PAD_X * 2,
            1,
            HAIRLINE,
        );
        let foot = compute_modern_footer_layout(
            &mut self.text,
            lay.x,
            lay.w,
            state.cfg.open_key_vk,
            state.using_controller,
            state_use_playstation_glyphs(state),
            eff_op,
            total,
            false,
        );
        self.text.draw(
            &mut self.canvas,
            &foot.badge_text,
            foot.badge_x,
            lay.footer_y + (lay.footer_h - foot.badge_h) / 2,
            MenuFont::Arial,
            12,
            true,
            TEXT_MUTED,
            None,
        );
        if let Some(fcx) = foot.scroll_arrows_cx {
            let fcy = lay.footer_y as f32 + lay.footer_h as f32 * 0.5;
            self.canvas.draw_scroll_arrows(fcx, fcy, TEXT_MUTED);
        }
        self.text.draw(
            &mut self.canvas,
            &foot.count_text,
            foot.count_x,
            lay.footer_y + (lay.footer_h - foot.count_h) / 2,
            MenuFont::Arial,
            13,
            true,
            ORANGE,
            None,
        );
    }

    fn vodka_description(&mut self, lay: &Layout, sel: &MenuItem) {
        if sel.description.is_empty() {
            return;
        }
        let desc_px = lay.font_value;
        let desc_lh = (desc_px + 4).max(15);
        let desc_tr = crate::i18n::tr(&sel.description);
        let lines = wrap_text_max_lines(
            &mut self.text,
            &desc_tr,
            MenuFont::Arial,
            desc_px,
            (lay.w - 30).max(80),
            3,
        );
        let desc_h = 16 + lines.len() as i32 * desc_lh;
        let mut desc_y = lay.footer_y + lay.footer_h + 8;
        if desc_y + desc_h > CANVAS_H as i32 - 8 {
            desc_y = (lay.header_y - desc_h - 8).max(8);
        }
        self.canvas
            .draw_soft_shadow(lay.x, desc_y, lay.w, desc_h, RADIUS, 0, 6, 12.0, 120);
        self.canvas
            .fill_rounded_rect(lay.x, desc_y, lay.w, desc_h, RADIUS, PANEL);
        self.canvas
            .fill_rounded_rect(lay.x + 8, desc_y + 8, 3, desc_h - 16, 1.5, ORANGE);
        self.canvas.stroke_rounded_rect(
            lay.x,
            desc_y,
            lay.w,
            desc_h,
            RADIUS,
            RADIUS,
            RADIUS,
            RADIUS,
            1.0,
            PANEL_EDGE,
        );
        for (i, line) in lines.iter().enumerate() {
            self.text.draw(
                &mut self.canvas,
                line,
                lay.x + 18,
                desc_y + 8 + i as i32 * desc_lh,
                MenuFont::Arial,
                desc_px,
                false,
                TEXT,
                None,
            );
        }
    }

    fn vodka_preview(
        &mut self,
        state: &MenyooState,
        lay: &Layout,
        selected: Option<&MenuItem>,
        selected_y: i32,
    ) {
        if let Some(sel) = selected {
            if let Some(prev) = sel.preview_colour {
                let (sw, sh) = (192, 96);
                let sx = if lay.x + lay.w + sw + 32 < self.canvas.logical_w() as i32 {
                    lay.x + lay.w + 20
                } else {
                    (lay.x - sw - 20).max(12)
                };
                let sy = selected_y.clamp(lay.header_y, CANVAS_H as i32 - sh - 24);
                self.canvas
                    .draw_soft_shadow(sx - 6, sy - 6, sw + 12, sh + 12, 12.0, 0, 8, 14.0, 135);
                self.canvas
                    .fill_rounded_rect(sx - 6, sy - 6, sw + 12, sh + 12, 12.0, PANEL);
                self.canvas.fill_rounded_rect(
                    sx,
                    sy,
                    sw,
                    sh,
                    8.0,
                    Rgba::new(prev.r, prev.g, prev.b, 255),
                );
                self.canvas.stroke_rounded_rect(
                    sx - 6,
                    sy - 6,
                    sw + 12,
                    sh + 12,
                    12.0,
                    12.0,
                    12.0,
                    12.0,
                    1.0,
                    PANEL_EDGE,
                );
                return;
            }
            if state.cfg.show_previews {
                if let Some(spec) = sel.preview_spec.as_ref() {
                    self.draw_preview_card(state, spec, lay.x, lay.header_y, lay.w);
                }
            }
        }
    }
}
