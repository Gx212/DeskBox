//! Frosted-glass box window rendering (analytical SDF + Win11 DWM Acrylic)
//! Supports dual view modes (Icons grid & compact List view), atomic docked reflow,
//! zero-flicker collapse/expand animations, inertial scrolling, cross-box item drag,
//! and inline rename.

use alloc::vec::Vec;

use crate::app::{with_app, AppState};
use crate::config::{save_config, BoxConfig, BoxSource, DockColumn, SortMode, ViewMode};
use crate::desktop::DesktopItem;
use crate::ffi::*;
use crate::gfx::SoftRenderer;
use crate::icons::IconCache;
use crate::rt::*;
use crate::theme::*;

pub const BOX_CLASS_NAME: &str = "DeskBox_GlassCard_v2";
pub const GHOST_CLASS_NAME: &str = "DeskBox_DragGhost_v2";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DragMode {
    None,
    PendingItem { item_idx: usize, start_sx: i32, start_sy: i32 },
    DraggingItem { item_idx: usize },
}

pub struct BoxWindow {
    pub id: u32,
    pub hwnd: HWND,
    pub dpi: u32,

    // Docked target rect & animated current rect (updated atomically via DeferWindowPos).
    pub cur_x: f32,
    pub cur_y: f32,
    pub cur_w: f32,
    pub cur_h: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub target_w: f32,
    pub target_h: f32,
    pub geom_initialized: bool,

    // Cached sorted indices into AppState.items.
    pub item_indices: Vec<usize>,

    // Interactive state.
    pub hover_window: bool,
    pub hover_header: bool,
    pub hover_view_btn: bool,
    pub hover_chevron: bool,
    pub hover_item: Option<usize>,
    pub selected_item: Option<usize>,
    pub drop_highlight: bool,
    pub hover_alpha: f32,
    pub drop_alpha: f32,
    pub chevron_rot: f32, // 0 = expanded, 1 = collapsed

    // Smooth inertial scrolling.
    pub scroll_y: f32,
    pub target_scroll_y: f32,
    pub max_scroll_y: f32,
    pub scrollbar_alpha: f32,

    // Item drag tracking (boxes themselves are docked to prevent overlap & DWM flicker).
    pub drag_mode: DragMode,
    pub tracking_leave: bool,

    // Inline rename child EDIT.
    pub rename_edit: HWND,
    pub rename_brush: HBRUSH,
    pub rename_font: HANDLE,

    // Pre-formatted UTF-16 strings to avoid per-frame allocations.
    title_u16: Vec<u16>,
    count_u16: Vec<u16>,
}

impl BoxWindow {
    pub fn new(id: u32, hwnd: HWND, dpi: u32, cfg: &BoxConfig) -> Self {
        Self {
            id,
            hwnd,
            dpi,
            cur_x: 0.0,
            cur_y: 0.0,
            cur_w: 280.0,
            cur_h: 120.0,
            target_x: 0.0,
            target_y: 0.0,
            target_w: 280.0,
            target_h: 120.0,
            geom_initialized: false,
            item_indices: Vec::new(),
            hover_window: false,
            hover_header: false,
            hover_view_btn: false,
            hover_chevron: false,
            hover_item: None,
            selected_item: None,
            drop_highlight: false,
            hover_alpha: 0.0,
            drop_alpha: 0.0,
            chevron_rot: if cfg.collapsed { 1.0 } else { 0.0 },
            scroll_y: 0.0,
            target_scroll_y: 0.0,
            max_scroll_y: 0.0,
            scrollbar_alpha: 0.0,
            drag_mode: DragMode::None,
            tracking_leave: false,
            rename_edit: core::ptr::null_mut(),
            rename_brush: core::ptr::null_mut(),
            rename_font: core::ptr::null_mut(),
            title_u16: to_wide(&cfg.title),
            count_u16: to_wide("0"),
        }
    }

    pub fn scale(&self) -> f32 {
        (self.dpi as f32) / 96.0
    }

    pub fn sync_title(&mut self, title: &str) {
        self.title_u16 = to_wide(title);
    }

    pub fn sync_count(&mut self, count: usize) {
        let mut s = alloc::string::String::new();
        push_u64(&mut s, count as u64);
        self.count_u16 = to_wide(&s);
    }

    pub fn destroy_rename_edit(&mut self) {
        unsafe {
            if !self.rename_edit.is_null() {
                let h = self.rename_edit;
                self.rename_edit = core::ptr::null_mut();
                DestroyWindow(h);
            }
            if !self.rename_brush.is_null() {
                DeleteObject(self.rename_brush);
                self.rename_brush = core::ptr::null_mut();
            }
            if !self.rename_font.is_null() {
                DeleteObject(self.rename_font);
                self.rename_font = core::ptr::null_mut();
            }
        }
    }

    pub fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.hwnd, core::ptr::null(), FALSE);
        }
    }

    /// Recompute max scroll offset from target docked box dimensions & view mode.
    pub fn recompute_scroll(&mut self, w_px: i32, h_px: i32, collapsed: bool, view: ViewMode) {
        if collapsed || self.item_indices.is_empty() {
            self.max_scroll_y = 0.0;
            self.target_scroll_y = 0.0;
            self.scroll_y = 0.0;
            return;
        }
        let s = self.scale();
        let w_dip = w_px as f32 / s;
        let h_dip = h_px as f32 / s;
        let content_h = match view {
            ViewMode::Icons => {
                let (_, _, rows, _) = self.grid_metrics(w_dip);
                CONTENT_PAD_TOP + (rows as f32) * CELL_HEIGHT + CONTENT_PAD_BOTTOM
            }
            ViewMode::List => LIST_PAD_Y * 2.0 + (self.item_indices.len() as f32) * LIST_ROW_HEIGHT,
        };
        let viewport_h = (h_dip - HEADER_HEIGHT).max(0.0);
        self.max_scroll_y = (content_h - viewport_h).max(0.0);
        self.target_scroll_y = clampf(self.target_scroll_y, 0.0, self.max_scroll_y);
        self.scroll_y = clampf(self.scroll_y, 0.0, self.max_scroll_y);
    }

    fn grid_metrics(&self, w_dip: f32) -> (usize, f32, usize, f32) {
        let inner = (w_dip - CONTENT_PAD_X * 2.0).max(CELL_WIDTH);
        let cols = ((inner / CELL_WIDTH) as usize).max(1);
        let cell_w = inner / (cols as f32);
        let count = self.item_indices.len();
        let rows = if count == 0 { 0 } else { (count + cols - 1) / cols };
        (cols, inner, rows, cell_w)
    }

    pub fn paint(
        &mut self,
        dst_hdc: HDC,
        gfx: &mut SoftRenderer,
        cfg: &BoxConfig,
        items: &[DesktopItem],
        icons: &mut IconCache,
    ) {
        unsafe {
            let mut rc = RECT::default();
            GetClientRect(self.hwnd, &mut rc);
            let w_px = rc.width().max(1);
            let h_px = rc.height().max(1);
            gfx.ensure_fonts(self.dpi);
            if !gfx.begin_frame(w_px, h_px) {
                return;
            }

            let s = self.scale();
            let w = w_px as f32;
            let h = h_px as f32;
            let rad = BOX_CORNER_RADIUS * s;
            let hdr_h = HEADER_HEIGHT * s;

            // Inner dark glass veil (slightly richer on hover).
            let veil_a = GLASS_VEIL.a + (GLASS_VEIL_HOVER.a - GLASS_VEIL.a) * self.hover_alpha;
            gfx.fill_round_rect(0.0, 0.0, w, h, rad, GLASS_VEIL.with_alpha(veil_a));

            if self.drop_alpha > 0.01 {
                gfx.fill_round_rect(
                    0.0,
                    0.0,
                    w,
                    h,
                    rad,
                    DROP_TARGET_WASH.with_alpha(DROP_TARGET_WASH.a * self.drop_alpha),
                );
            }

            // Header bar soft sheen clipped seamlessly to rounded top corners.
            let hdr_bg_a = HEADER_BG.a
                + (HEADER_BG_HOVER.a - HEADER_BG.a) * if self.hover_header { 1.0 } else { 0.0 };
            gfx.set_clip_y(0, (hdr_h.min(h)) as i32);
            gfx.fill_round_rect(0.0, 0.0, w, hdr_h + rad, rad, HEADER_BG.with_alpha(hdr_bg_a));
            gfx.reset_clip();

            let expand_t = 1.0 - self.chevron_rot;
            if expand_t > 0.05 && h > hdr_h + 2.0 {
                gfx.draw_hline(
                    (10.0 * s) as i32,
                    (w - 10.0 * s).max(10.0 * s) as i32,
                    (hdr_h - 0.5) as i32,
                    HEADER_DIVIDER.with_alpha(HEADER_DIVIDER.a * expand_t),
                );
            }

            // Header category dot.
            gfx.fill_circle(16.0 * s, hdr_h * 0.5, 3.3 * s, cfg.category.dot_color());

            // Header buttons layout (right-to-left): chevron, view toggle, count pill.
            let chev_cx = w - 18.0 * s;
            let view_cx = w - 42.0 * s;
            let chev_cy = hdr_h * 0.5;

            let pill_w = (if self.count_u16.len() <= 1 {
                22.0
            } else if self.count_u16.len() == 2 {
                28.0
            } else {
                34.0
            }) * s;
            let pill_r = w - 58.0 * s;
            let pill_l = pill_r - pill_w;

            // Header title.
            if self.rename_edit.is_null() {
                gfx.draw_text(
                    &self.title_u16,
                    gfx.font_title,
                    (26.0 * s) as i32,
                    0,
                    ((pill_l - 8.0 * s).max(36.0 * s)) as i32,
                    hdr_h as i32,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                    TEXT_TITLE,
                    0.35,
                );
            }

            // Count pill.
            if pill_l > 52.0 * s {
                let pt0 = hdr_h * 0.5 - 9.5 * s;
                let pb0 = hdr_h * 0.5 + 9.5 * s;
                gfx.fill_round_rect(pill_l, pt0, pill_r, pb0, 9.5 * s, COUNT_PILL_BG);
                gfx.draw_text(
                    &self.count_u16,
                    gfx.font_count,
                    pill_l as i32,
                    pt0 as i32,
                    pill_r as i32,
                    pb0 as i32,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    TEXT_COUNT,
                    0.0,
                );
            }

            // View toggle button (`≡` when in Icons mode -> click switches to List; `⊞` when in List mode -> click switches to Icons).
            if self.hover_view_btn {
                gfx.fill_round_rect(
                    view_cx - 11.0 * s,
                    chev_cy - 11.0 * s,
                    view_cx + 11.0 * s,
                    chev_cy + 11.0 * s,
                    6.0 * s,
                    CHEVRON_HOVER_BG,
                );
            }
            match cfg.view {
                ViewMode::Icons => {
                    // Draw minimalist 3-line list glyph (meaning: switch to list view).
                    for dy in [-3.6f32, 0.0, 3.6] {
                        let y = chev_cy + dy * s;
                        gfx.draw_line_aa(view_cx - 5.0 * s, y, view_cx + 5.0 * s, y, 1.35 * s, CHEVRON_COLOR);
                    }
                }
                ViewMode::List => {
                    // Draw minimalist 2×2 grid glyph (meaning: switch to icons view).
                    let gs = 3.8 * s;
                    let gp = 1.4 * s;
                    gfx.fill_round_rect(view_cx - gs - gp * 0.5, chev_cy - gs - gp * 0.5, view_cx - gp * 0.5, chev_cy - gp * 0.5, 1.0 * s, CHEVRON_COLOR);
                    gfx.fill_round_rect(view_cx + gp * 0.5, chev_cy - gs - gp * 0.5, view_cx + gs + gp * 0.5, chev_cy - gp * 0.5, 1.0 * s, CHEVRON_COLOR);
                    gfx.fill_round_rect(view_cx - gs - gp * 0.5, chev_cy + gp * 0.5, view_cx - gp * 0.5, chev_cy + gs + gp * 0.5, 1.0 * s, CHEVRON_COLOR);
                    gfx.fill_round_rect(view_cx + gp * 0.5, chev_cy + gp * 0.5, view_cx + gs + gp * 0.5, chev_cy + gs + gp * 0.5, 1.0 * s, CHEVRON_COLOR);
                }
            }

            // Collapse chevron button.
            if self.hover_chevron {
                gfx.fill_round_rect(
                    chev_cx - 11.0 * s,
                    chev_cy - 11.0 * s,
                    chev_cx + 11.0 * s,
                    chev_cy + 11.0 * s,
                    6.0 * s,
                    CHEVRON_HOVER_BG,
                );
            }
            let t = self.chevron_rot;
            let p0x = chev_cx + (-4.0 + t * 2.5) * s;
            let p0y = chev_cy + (-2.0 - t * 2.0) * s;
            let p1x = chev_cx + (t * 2.5) * s;
            let p1y = chev_cy + (2.2 - t * 2.2) * s;
            let p2x = chev_cx + (4.0 - t * 5.5) * s;
            let p2y = chev_cy + (-2.0 + t * 6.0) * s;
            gfx.draw_line_aa(p0x, p0y, p1x, p1y, 1.6 * s, CHEVRON_COLOR);
            gfx.draw_line_aa(p1x, p1y, p2x, p2y, 1.6 * s, CHEVRON_COLOR);

            // Body content.
            if h > hdr_h + 6.0 * s {
                gfx.set_clip_y(hdr_h as i32, (h - 2.0 * s) as i32);

                if self.item_indices.is_empty() {
                    let hint_str = if cfg.source == BoxSource::Downloads {
                        "近 24 小时暂无新下载"
                    } else {
                        "暂无项目，可拖入桌面文件"
                    };
                    let hint = to_wide(hint_str);
                    gfx.draw_text(
                        &hint,
                        gfx.font_empty,
                        (12.0 * s) as i32,
                        (hdr_h + 4.0 * s) as i32,
                        ((w - 12.0 * s).max(20.0 * s)) as i32,
                        (h - 4.0 * s) as i32,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                        TEXT_MUTED,
                        0.0,
                    );
                } else {
                    match cfg.view {
                        ViewMode::Icons => {
                            let w_dip = w / s;
                            let (cols, _, _, cell_w_dip) = self.grid_metrics(w_dip);
                            let cell_w = cell_w_dip * s;
                            let cell_h = CELL_HEIGHT * s;
                            let icon_sz = ICON_SIZE * s;
                            let visible_top = hdr_h - cell_h;
                            let visible_bot = h + cell_h;

                            for (pos, &it_idx) in self.item_indices.iter().enumerate() {
                                let Some(item) = items.get(it_idx) else { continue };
                                let col = pos % cols;
                                let row = pos / cols;
                                let x0 = CONTENT_PAD_X * s + (col as f32) * cell_w;
                                let y0 = hdr_h + CONTENT_PAD_TOP * s + (row as f32) * cell_h - self.scroll_y * s;
                                if y0 + cell_h < visible_top || y0 > visible_bot {
                                    continue;
                                }

                                let is_sel = self.selected_item == Some(pos);
                                let is_hov = self.hover_item == Some(pos);
                                if is_sel || is_hov {
                                    let fill = if is_sel { ITEM_SELECT_BG } else { ITEM_HOVER_BG };
                                    let bdr = if is_sel { ITEM_SELECT_BORDER } else { ITEM_HOVER_BORDER };
                                    let irad = ITEM_CORNER_RADIUS * s;
                                    gfx.fill_round_rect(x0 + 2.0 * s, y0 + 2.0 * s, x0 + cell_w - 2.0 * s, y0 + cell_h - 2.0 * s, irad, fill);
                                    gfx.stroke_round_rect(x0 + 2.5 * s, y0 + 2.5 * s, x0 + cell_w - 2.5 * s, y0 + cell_h - 2.5 * s, irad - 0.5, 1.0, bdr, bdr, bdr);
                                }

                                let icon_x = x0 + (cell_w - icon_sz) * 0.5;
                                let icon_y = y0 + ICON_TOP_PAD * s;
                                if item.sys_icon_index >= 0 {
                                    if let Some(raw) = icons.get_raw(item.sys_icon_index, &item.full_path) {
                                        gfx.draw_icon(raw, icon_x, icon_y, icon_sz, icon_sz, 1.0);
                                    }
                                }

                                let label_top = icon_y + icon_sz + LABEL_TOP_GAP * s;
                                gfx.draw_text(
                                    &item.display_u16,
                                    gfx.font_label,
                                    (x0 + 3.0 * s) as i32,
                                    label_top as i32,
                                    (x0 + cell_w - 3.0 * s) as i32,
                                    (y0 + cell_h - 2.0 * s) as i32,
                                    DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS | DT_NOPREFIX,
                                    TEXT_ITEM,
                                    0.50,
                                );
                            }
                        }
                        ViewMode::List => {
                            let row_h = LIST_ROW_HEIGHT * s;
                            let icon_sz = LIST_ICON_SIZE * s;
                            let pad_x = CONTENT_PAD_X * s;
                            let visible_top = hdr_h - row_h;
                            let visible_bot = h + row_h;
                            let meta_w = 58.0 * s;

                            for (pos, &it_idx) in self.item_indices.iter().enumerate() {
                                let Some(item) = items.get(it_idx) else { continue };
                                let y0 = hdr_h + LIST_PAD_Y * s + (pos as f32) * row_h - self.scroll_y * s;
                                if y0 + row_h < visible_top || y0 > visible_bot {
                                    continue;
                                }
                                let rx0 = pad_x - 2.0 * s;
                                let rx1 = w - pad_x + 2.0 * s;
                                let is_sel = self.selected_item == Some(pos);
                                let is_hov = self.hover_item == Some(pos);
                                if is_sel || is_hov {
                                    let fill = if is_sel { ITEM_SELECT_BG } else { ITEM_HOVER_BG };
                                    let bdr = if is_sel { ITEM_SELECT_BORDER } else { ITEM_HOVER_BORDER };
                                    gfx.fill_round_rect(rx0, y0 + 1.0 * s, rx1, y0 + row_h - 1.0 * s, 6.0 * s, fill);
                                    gfx.stroke_round_rect(rx0 + 0.5, y0 + 1.5 * s, rx1 - 0.5, y0 + row_h - 1.5 * s, 5.5 * s, 1.0, bdr, bdr, bdr);
                                }

                                let icon_x = rx0 + 7.0 * s;
                                let icon_y = y0 + (row_h - icon_sz) * 0.5;
                                if item.sys_icon_index >= 0 {
                                    if let Some(raw) = icons.get_raw(item.sys_icon_index, &item.full_path) {
                                        gfx.draw_icon(raw, icon_x, icon_y, icon_sz, icon_sz, 1.0);
                                    }
                                }

                                let name_l = icon_x + icon_sz + 8.0 * s;
                                let name_r = if item.meta_u16.is_empty() {
                                    rx1 - 8.0 * s
                                } else {
                                    (rx1 - meta_w - 8.0 * s).max(name_l + 30.0 * s)
                                };
                                gfx.draw_text(
                                    &item.display_u16,
                                    gfx.font_label,
                                    name_l as i32,
                                    y0 as i32,
                                    name_r as i32,
                                    (y0 + row_h) as i32,
                                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                                    TEXT_ITEM,
                                    0.40,
                                );

                                if !item.meta_u16.is_empty() {
                                    gfx.draw_text(
                                        &item.meta_u16,
                                        gfx.font_count,
                                        (rx1 - meta_w - 6.0 * s) as i32,
                                        y0 as i32,
                                        (rx1 - 8.0 * s) as i32,
                                        (y0 + row_h) as i32,
                                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                                        TEXT_META,
                                        0.0,
                                    );
                                }
                            }
                        }
                    }
                }

                // Minimalist fading overlay scrollbar pill.
                if self.max_scroll_y > 1.0 && self.scrollbar_alpha > 0.01 {
                    let viewport_h = (h - hdr_h - 8.0 * s).max(16.0 * s);
                    let total_h = viewport_h + self.max_scroll_y * s;
                    let thumb_h = ((viewport_h / total_h) * viewport_h).max(24.0 * s).min(viewport_h);
                    let frac = (self.scroll_y / self.max_scroll_y).clamp(0.0, 1.0);
                    let thumb_y = hdr_h + 4.0 * s + frac * (viewport_h - thumb_h);
                    gfx.fill_round_rect(
                        w - 6.0 * s,
                        thumb_y,
                        w - 2.5 * s,
                        thumb_y + thumb_h,
                        2.0 * s,
                        SCROLLBAR_THUMB.with_alpha(SCROLLBAR_THUMB.a * self.scrollbar_alpha),
                    );
                }

                gfx.reset_clip();
            }

            // Outer specular hairline border.
            if self.drop_alpha > 0.05 {
                let c = BORDER_DROP_TARGET.with_alpha(0.35 + 0.55 * self.drop_alpha);
                gfx.stroke_round_rect(0.75, 0.75, w - 0.75, h - 0.75, rad - 0.75, 1.6 * s, c, c, c);
            } else {
                let top_c = if self.hover_window { Rgba::hex(0xFFFFFF, 0.30) } else { BORDER_TOP_SPECULAR };
                let mid_c = if self.hover_window { BORDER_ACTIVE } else { BORDER_OUTER };
                let bot_c = Rgba::hex(0xFFFFFF, if self.hover_window { 0.11 } else { 0.055 });
                gfx.stroke_round_rect(0.5, 0.5, w - 0.5, h - 0.5, rad - 0.5, 1.0, top_c, mid_c, bot_c);
            }

            gfx.present(dst_hdc, w_px, h_px);
        }
    }

    pub fn hit_chevron(&self, cx: i32, cy: i32, w: i32) -> bool {
        let s = self.scale();
        let x_dip = cx as f32 / s;
        let y_dip = cy as f32 / s;
        let w_dip = w as f32 / s;
        x_dip >= w_dip - 30.0 && x_dip <= w_dip - 4.0 && y_dip >= 4.0 && y_dip <= HEADER_HEIGHT - 4.0
    }

    pub fn hit_view_btn(&self, cx: i32, cy: i32, w: i32) -> bool {
        let s = self.scale();
        let x_dip = cx as f32 / s;
        let y_dip = cy as f32 / s;
        let w_dip = w as f32 / s;
        x_dip >= w_dip - 54.0 && x_dip < w_dip - 30.0 && y_dip >= 4.0 && y_dip <= HEADER_HEIGHT - 4.0
    }

    pub fn hit_item(&self, cx: i32, cy: i32, w: i32, h: i32, collapsed: bool, view: ViewMode) -> Option<usize> {
        if collapsed || self.item_indices.is_empty() {
            return None;
        }
        let s = self.scale();
        let x_dip = cx as f32 / s;
        let y_dip = cy as f32 / s;
        let w_dip = w as f32 / s;
        let h_dip = h as f32 / s;
        if y_dip < HEADER_HEIGHT || y_dip >= h_dip - 2.0 {
            return None;
        }
        match view {
            ViewMode::Icons => {
                let (cols, _, _, cell_w) = self.grid_metrics(w_dip);
                if x_dip < CONTENT_PAD_X || x_dip >= CONTENT_PAD_X + (cols as f32) * cell_w {
                    return None;
                }
                let col = ((x_dip - CONTENT_PAD_X) / cell_w) as usize;
                let rel_y = y_dip - HEADER_HEIGHT - CONTENT_PAD_TOP + self.scroll_y;
                if rel_y < 0.0 {
                    return None;
                }
                let row = (rel_y / CELL_HEIGHT) as usize;
                let pos = row * cols + col;
                if pos < self.item_indices.len() { Some(pos) } else { None }
            }
            ViewMode::List => {
                if x_dip < CONTENT_PAD_X - 2.0 || x_dip >= w_dip - CONTENT_PAD_X + 2.0 {
                    return None;
                }
                let rel_y = y_dip - HEADER_HEIGHT - LIST_PAD_Y + self.scroll_y;
                if rel_y < 0.0 {
                    return None;
                }
                let row = (rel_y / LIST_ROW_HEIGHT) as usize;
                if row < self.item_indices.len() { Some(row) } else { None }
            }
        }
    }

    /// Advance damped spring animations. Returns `(still_active, geom_changed)`.
    pub fn tick(&mut self, dt: f32, collapsed: bool) -> (bool, bool) {
        let mut active = false;
        let mut dirty = false;
        let mut geom_changed = false;

        let target_chev = if collapsed { 1.0 } else { 0.0 };
        if absf(self.chevron_rot - target_chev) > 0.005 {
            self.chevron_rot += (target_chev - self.chevron_rot) * smooth_factor(ANIM_SPEED_COLLAPSE, dt);
            active = true;
            dirty = true;
        } else {
            self.chevron_rot = target_chev;
        }

        let geom_dist = absf(self.cur_x - self.target_x)
            + absf(self.cur_y - self.target_y)
            + absf(self.cur_w - self.target_w)
            + absf(self.cur_h - self.target_h);
        if geom_dist > 0.8 {
            let f = smooth_factor(ANIM_SPEED_COLLAPSE, dt);
            self.cur_x += (self.target_x - self.cur_x) * f;
            self.cur_y += (self.target_y - self.cur_y) * f;
            self.cur_w += (self.target_w - self.cur_w) * f;
            self.cur_h += (self.target_h - self.cur_h) * f;
            active = true;
            dirty = true;
            geom_changed = true;
        } else if geom_dist > 0.0 {
            self.cur_x = self.target_x;
            self.cur_y = self.target_y;
            self.cur_w = self.target_w;
            self.cur_h = self.target_h;
            dirty = true;
            geom_changed = true;
        }

        let target_hov = if self.hover_window { 1.0 } else { 0.0 };
        if absf(self.hover_alpha - target_hov) > 0.01 {
            self.hover_alpha += (target_hov - self.hover_alpha) * smooth_factor(ANIM_SPEED_FADE, dt);
            active = true;
            dirty = true;
        } else {
            self.hover_alpha = target_hov;
        }

        let target_drop = if self.drop_highlight { 1.0 } else { 0.0 };
        if absf(self.drop_alpha - target_drop) > 0.01 {
            self.drop_alpha += (target_drop - self.drop_alpha) * smooth_factor(22.0, dt);
            active = true;
            dirty = true;
        } else {
            self.drop_alpha = target_drop;
        }

        let scrolling = absf(self.scroll_y - self.target_scroll_y) > 0.4;
        if scrolling {
            self.scroll_y += (self.target_scroll_y - self.scroll_y) * smooth_factor(ANIM_SPEED_SCROLL, dt);
            active = true;
            dirty = true;
        } else if self.scroll_y != self.target_scroll_y {
            self.scroll_y = self.target_scroll_y;
            dirty = true;
        }

        let target_sb = if self.max_scroll_y > 1.0 && (self.hover_window || scrolling) {
            1.0
        } else {
            0.0
        };
        if absf(self.scrollbar_alpha - target_sb) > 0.01 {
            self.scrollbar_alpha += (target_sb - self.scrollbar_alpha) * smooth_factor(10.0, dt);
            active = true;
            dirty = true;
        } else {
            self.scrollbar_alpha = target_sb;
        }

        if dirty && !geom_changed {
            self.invalidate();
        }
        (active, geom_changed)
    }
}

pub fn register_box_classes(hinstance: HINSTANCE) {
    unsafe {
        // Intentionally NO CS_HREDRAW/CS_VREDRAW to eliminate flicker on Acrylic resize.
        let cls = to_wide_null(BOX_CLASS_NAME);
        let wc = WNDCLASSEXW {
            cbSize: core::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(box_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: core::ptr::null_mut(),
            hCursor: LoadCursorW(core::ptr::null_mut(), IDC_ARROW as LPCWSTR),
            hbrBackground: core::ptr::null_mut(),
            lpszMenuName: core::ptr::null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: core::ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let gcls = to_wide_null(GHOST_CLASS_NAME);
        let gwc = WNDCLASSEXW {
            cbSize: core::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(ghost_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: core::ptr::null_mut(),
            hCursor: LoadCursorW(core::ptr::null_mut(), IDC_ARROW as LPCWSTR),
            hbrBackground: core::ptr::null_mut(),
            lpszMenuName: core::ptr::null(),
            lpszClassName: gcls.as_ptr(),
            hIconSm: core::ptr::null_mut(),
        };
        RegisterClassExW(&gwc);
    }
}

pub fn create_box_hwnd(hinstance: HINSTANCE, owner: HWND, cfg: &BoxConfig) -> HWND {
    unsafe {
        let cls = to_wide_null(BOX_CLASS_NAME);
        let title = to_wide_null(&cfg.title);
        let mut hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            cls.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
            0,
            0,
            280,
            120,
            owner,
            core::ptr::null_mut(),
            hinstance,
            core::ptr::null_mut(),
        );
        if hwnd.is_null() && !owner.is_null() {
            hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                cls.as_ptr(),
                title.as_ptr(),
                WS_POPUP | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                280,
                120,
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                hinstance,
                core::ptr::null_mut(),
            );
        }
        if !hwnd.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cfg.id as isize);
            let dark: u32 = 1;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&dark as *const u32).cast(), 4);
            let corner: u32 = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&corner as *const u32).cast(), 4);
            let no_border: u32 = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, (&no_border as *const u32).cast(), 4);
            let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
            let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
            // Apply Acrylic backdrop ONCE at window creation (never re-apply on mouse events!).
            apply_acrylic_backdrop(hwnd, ACRYLIC_TINT_ABGR, true);
        }
        hwnd
    }
}

pub fn begin_inline_rename(app: &mut AppState, box_id: u32) {
    let Some(pos) = app.boxes.iter().position(|b| b.id == box_id) else { return };
    let Some(cfg) = app.config.boxes.iter().find(|c| c.id == box_id) else { return };
    let bw = &mut app.boxes[pos];
    bw.destroy_rename_edit();

    unsafe {
        let mut rc = RECT::default();
        GetClientRect(bw.hwnd, &mut rc);
        let s = bw.scale();
        let x = (24.0 * s) as i32;
        let y = (6.0 * s) as i32;
        let w = (rc.width() - (118.0 * s) as i32).max((80.0 * s) as i32);
        let h = ((HEADER_HEIGHT - 12.0) * s) as i32;

        let cls = to_wide_null("EDIT");
        let txt = to_wide_null(&cfg.title);
        let edit = CreateWindowExW(
            0,
            cls.as_ptr(),
            txt.as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL,
            x,
            y,
            w,
            h,
            bw.hwnd,
            101usize as HMENU,
            app.hinstance,
            core::ptr::null_mut(),
        );
        if edit.is_null() {
            return;
        }
        let font_name = to_wide_null("Microsoft YaHei UI");
        let fh = -((13.0 * s) as i32);
        let hfont = CreateFontW(fh, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, font_name.as_ptr());
        if !hfont.is_null() {
            SendMessageW(edit, 0x0030, hfont as WPARAM, TRUE as LPARAM);
            bw.rename_font = hfont;
        }
        bw.rename_brush = CreateSolidBrush(0x00_19_14_11);
        bw.rename_edit = edit;
        let prev = SetWindowLongPtrW(edit, -4, rename_edit_proc as *const () as usize as isize);
        SetWindowLongPtrW(edit, GWLP_USERDATA, prev);
        SetForegroundWindow(bw.hwnd);
        SetFocus(edit);
        SendMessageW(edit, 0x00B1, 0, -1);
        bw.invalidate();
    }
}

unsafe extern "system" fn rename_edit_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let prev: WNDPROC = {
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA);
        if p == 0 { None } else { core::mem::transmute(p) }
    };
    match msg {
        WM_KEYDOWN => {
            if wparam == VK_RETURN {
                commit_rename_from_edit(hwnd, true);
                return 0;
            } else if wparam == VK_ESCAPE {
                commit_rename_from_edit(hwnd, false);
                return 0;
            }
        }
        WM_KILLFOCUS => {
            commit_rename_from_edit(hwnd, true);
            return 0;
        }
        _ => {}
    }
    if let Some(f) = prev {
        f(hwnd, msg, wparam, lparam)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe fn commit_rename_from_edit(edit: HWND, save: bool) {
    let mut text_buf = [0u16; 128];
    let n = GetWindowTextW(edit, text_buf.as_mut_ptr(), text_buf.len() as i32);
    let new_title = if n > 0 {
        alloc::string::String::from_utf16_lossy(&text_buf[..n as usize])
    } else {
        alloc::string::String::new()
    };
    let trimmed = new_title.trim();

    with_app(|app| {
        if let Some(idx) = app.boxes.iter().position(|b| b.rename_edit == edit) {
            let id = app.boxes[idx].id;
            app.boxes[idx].destroy_rename_edit();
            if save && !trimmed.is_empty() {
                if let Some(cfg) = app.config.boxes.iter_mut().find(|c| c.id == id) {
                    cfg.title = alloc::string::String::from(trimmed);
                }
                app.boxes[idx].sync_title(trimmed);
                SetWindowTextW(app.boxes[idx].hwnd, to_wide_null(trimmed).as_ptr());
                save_config(&app.config);
            }
            app.boxes[idx].invalidate();
        }
    });
}

unsafe extern "system" fn ghost_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE,
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_app(|app| app.paint_ghost(hdc));
            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn box_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let box_id = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as u32;

    match msg {
        WM_ERASEBKGND => 1,
        WM_MOUSEACTIVATE => MA_NOACTIVATE,

        WM_WINDOWPOSCHANGING => {
            let wp = lparam as *mut WINDOWPOS;
            if !wp.is_null() {
                // Only adjust Z-order when Windows actually requests a Z-order change;
                // avoids triggering DWM flicker storms during normal move/size animations.
                if ((*wp).flags & SWP_NOZORDER) == 0 && (*wp).hwndInsertAfter != HWND_BOTTOM {
                    (*wp).hwndInsertAfter = HWND_BOTTOM;
                }
            }
            0
        }

        WM_CTLCOLOREDIT => {
            let mut ret: LRESULT = 0;
            with_app(|app| {
                if let Some(bw) = app.boxes.iter().find(|b| b.id == box_id) {
                    if !bw.rename_brush.is_null() {
                        SetTextColor(wparam as HDC, 0x00_FA_F7_F5);
                        SetBkColor(wparam as HDC, 0x00_19_14_11);
                        ret = bw.rename_brush as LRESULT;
                    }
                }
            });
            if ret != 0 { ret } else { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }

        WM_PAINT => {
            let mut ps: PAINTSTRUCT = core::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_app(|app| {
                if let (Some(bi), Some(ci)) = (
                    app.boxes.iter().position(|b| b.id == box_id),
                    app.config.boxes.iter().position(|c| c.id == box_id),
                ) {
                    let cfg = app.config.boxes[ci].clone();
                    app.boxes[bi].paint(hdc, &mut app.gfx, &cfg, &app.items, &mut app.icons);
                }
            });
            EndPaint(hwnd, &ps);
            0
        }

        WM_SIZE => {
            let w = (lparam & 0xFFFF) as i32;
            let h = ((lparam >> 16) & 0xFFFF) as i32;
            with_app(|app| {
                if let (Some(bi), Some(ci)) = (
                    app.boxes.iter().position(|b| b.id == box_id),
                    app.config.boxes.iter().position(|c| c.id == box_id),
                ) {
                    let c = &app.config.boxes[ci];
                    app.boxes[bi].recompute_scroll(w, h, c.collapsed, c.view);
                    app.boxes[bi].invalidate();
                }
            });
            0
        }

        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            with_app(|app| {
                if let Some(bw) = app.boxes.iter_mut().find(|b| b.id == box_id) {
                    bw.dpi = new_dpi;
                }
                app.relayout_all_boxes(false);
            });
            0
        }

        WM_SETCURSOR => {
            let mut handled = false;
            with_app(|app| {
                if let Some(bw) = app.boxes.iter().find(|b| b.id == box_id) {
                    let cur = if bw.hover_chevron || bw.hover_view_btn || bw.hover_item.is_some() {
                        IDC_HAND
                    } else {
                        IDC_ARROW
                    };
                    SetCursor(LoadCursorW(core::ptr::null_mut(), cur as LPCWSTR));
                    handled = true;
                }
            });
            if handled { 1 } else { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }

        WM_MOUSEMOVE => {
            let cx = (lparam & 0xFFFF) as i16 as i32;
            let cy = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            with_app(|app| handle_mouse_move(app, box_id, cx, cy));
            0
        }

        WM_MOUSELEAVE => {
            with_app(|app| {
                if let Some(bw) = app.boxes.iter_mut().find(|b| b.id == box_id) {
                    bw.tracking_leave = false;
                    bw.hover_window = false;
                    bw.hover_header = false;
                    bw.hover_view_btn = false;
                    bw.hover_chevron = false;
                    bw.hover_item = None;
                    bw.invalidate();
                }
                app.ensure_anim_timer();
            });
            0
        }

        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as f32;
            with_app(|app| {
                if let (Some(bi), Some(ci)) = (
                    app.boxes.iter().position(|b| b.id == box_id),
                    app.config.boxes.iter().position(|c| c.id == box_id),
                ) {
                    if !app.config.boxes[ci].collapsed && app.boxes[bi].max_scroll_y > 0.5 {
                        let step = -(delta / 120.0) * WHEEL_STEP;
                        let bw = &mut app.boxes[bi];
                        bw.target_scroll_y = clampf(bw.target_scroll_y + step, 0.0, bw.max_scroll_y);
                        bw.scrollbar_alpha = 1.0;
                        app.ensure_anim_timer();
                    }
                }
            });
            0
        }

        WM_LBUTTONDOWN => {
            let cx = (lparam & 0xFFFF) as i16 as i32;
            let cy = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            with_app(|app| handle_lbutton_down(app, box_id, cx, cy));
            0
        }

        WM_LBUTTONUP => {
            with_app(|app| handle_lbutton_up(app, box_id));
            0
        }

        WM_LBUTTONDBLCLK => {
            let cx = (lparam & 0xFFFF) as i16 as i32;
            let cy = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            with_app(|app| handle_lbutton_dblclk(app, box_id, cx, cy));
            0
        }

        WM_RBUTTONUP => {
            let cx = (lparam & 0xFFFF) as i16 as i32;
            let cy = ((lparam >> 16) & 0xFFFF) as i16 as i32;
            with_app(|app| handle_rbutton_up(app, box_id, cx, cy));
            0
        }

        WM_KEYDOWN => {
            if wparam == VK_ESCAPE {
                with_app(|app| app.cancel_drag());
            } else if wparam == VK_F5 {
                with_app(|app| app.refresh_desktop());
            } else if wparam == VK_F2 {
                with_app(|app| begin_inline_rename(app, box_id));
            }
            0
        }

        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn handle_mouse_move(app: &mut AppState, box_id: u32, cx: i32, cy: i32) {
    let Some(bi) = app.boxes.iter().position(|b| b.id == box_id) else { return };
    let Some(ci) = app.config.boxes.iter().position(|c| c.id == box_id) else { return };

    let hwnd = app.boxes[bi].hwnd;
    if !app.boxes[bi].tracking_leave {
        let mut tme = TRACKMOUSEEVENT {
            cbSize: core::mem::size_of::<TRACKMOUSEEVENT>() as DWORD,
            dwFlags: TME_LEAVE,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        TrackMouseEvent(&mut tme);
        app.boxes[bi].tracking_leave = true;
    }

    let mut pt_scr = POINT::default();
    GetCursorPos(&mut pt_scr);

    match app.boxes[bi].drag_mode {
        DragMode::PendingItem { item_idx, start_sx, start_sy } => {
            if (pt_scr.x - start_sx).abs() >= 6 || (pt_scr.y - start_sy).abs() >= 6 {
                app.boxes[bi].drag_mode = DragMode::DraggingItem { item_idx };
                app.begin_item_drag(box_id, item_idx, pt_scr);
            }
            return;
        }
        DragMode::DraggingItem { .. } => {
            app.update_item_drag(pt_scr);
            return;
        }
        DragMode::None => {}
    }

    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let collapsed = app.config.boxes[ci].collapsed;
    let view = app.config.boxes[ci].view;
    let bw = &mut app.boxes[bi];
    let prev_win = bw.hover_window;
    let prev_hdr = bw.hover_header;
    let prev_vb = bw.hover_view_btn;
    let prev_ch = bw.hover_chevron;
    let prev_it = bw.hover_item;

    bw.hover_window = true;
    bw.hover_header = (cy as f32 / bw.scale()) < HEADER_HEIGHT;
    bw.hover_view_btn = bw.hit_view_btn(cx, cy, rc.width());
    bw.hover_chevron = bw.hit_chevron(cx, cy, rc.width());
    bw.hover_item = if bw.hover_header {
        None
    } else {
        bw.hit_item(cx, cy, rc.width(), rc.height(), collapsed, view)
    };

    if !prev_win || prev_hdr != bw.hover_header || prev_vb != bw.hover_view_btn || prev_ch != bw.hover_chevron || prev_it != bw.hover_item {
        bw.invalidate();
        app.ensure_anim_timer();
    }
}

unsafe fn handle_lbutton_down(app: &mut AppState, box_id: u32, cx: i32, cy: i32) {
    let Some(bi) = app.boxes.iter().position(|b| b.id == box_id) else { return };
    let Some(ci) = app.config.boxes.iter().position(|c| c.id == box_id) else { return };
    let hwnd = app.boxes[bi].hwnd;
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let collapsed = app.config.boxes[ci].collapsed;
    let view = app.config.boxes[ci].view;
    let source = app.config.boxes[ci].source;

    if app.boxes[bi].hit_chevron(cx, cy, rc.width()) {
        toggle_box_collapse(app, box_id);
        return;
    }
    if app.boxes[bi].hit_view_btn(cx, cy, rc.width()) {
        toggle_box_view_mode(app, box_id);
        return;
    }

    let hit = app.boxes[bi].hit_item(cx, cy, rc.width(), rc.height(), collapsed, view);
    for b in &mut app.boxes {
        if b.id != box_id && b.selected_item.is_some() {
            b.selected_item = None;
            b.invalidate();
        }
    }
    if let Some(pos) = hit {
        let item_idx = app.boxes[bi].item_indices[pos];
        let mut pt_scr = POINT::default();
        GetCursorPos(&mut pt_scr);
        let bw = &mut app.boxes[bi];
        bw.selected_item = Some(pos);
        // Only desktop items can be reassigned across desktop boxes.
        if source == BoxSource::Desktop {
            bw.drag_mode = DragMode::PendingItem {
                item_idx,
                start_sx: pt_scr.x,
                start_sy: pt_scr.y,
            };
            SetCapture(hwnd);
        }
        bw.invalidate();
    } else {
        let bw = &mut app.boxes[bi];
        bw.selected_item = None;
        bw.invalidate();
    }
}

unsafe fn handle_lbutton_up(app: &mut AppState, box_id: u32) {
    let Some(bi) = app.boxes.iter().position(|b| b.id == box_id) else { return };
    let mode = app.boxes[bi].drag_mode;
    app.boxes[bi].drag_mode = DragMode::None;

    match mode {
        DragMode::PendingItem { .. } => {
            ReleaseCapture();
        }
        DragMode::DraggingItem { .. } => {
            ReleaseCapture();
            let mut pt_scr = POINT::default();
            GetCursorPos(&mut pt_scr);
            app.finish_item_drag(pt_scr);
        }
        DragMode::None => {}
    }
}

unsafe fn handle_lbutton_dblclk(app: &mut AppState, box_id: u32, cx: i32, cy: i32) {
    let Some(bi) = app.boxes.iter().position(|b| b.id == box_id) else { return };
    let Some(ci) = app.config.boxes.iter().position(|c| c.id == box_id) else { return };
    let mut rc = RECT::default();
    GetClientRect(app.boxes[bi].hwnd, &mut rc);
    let collapsed = app.config.boxes[ci].collapsed;
    let view = app.config.boxes[ci].view;

    if (cy as f32 / app.boxes[bi].scale()) < HEADER_HEIGHT {
        if !app.boxes[bi].hit_chevron(cx, cy, rc.width())
            && !app.boxes[bi].hit_view_btn(cx, cy, rc.width())
        {
            toggle_box_collapse(app, box_id);
        }
        return;
    }

    if let Some(pos) = app.boxes[bi].hit_item(cx, cy, rc.width(), rc.height(), collapsed, view) {
        let it_idx = app.boxes[bi].item_indices[pos];
        if let Some(item) = app.items.get(it_idx) {
            launch_item(item);
        }
    }
}

pub fn toggle_box_collapse(app: &mut AppState, box_id: u32) {
    let Some(ci) = app.config.boxes.iter().position(|c| c.id == box_id) else { return };
    let collapsed = !app.config.boxes[ci].collapsed;
    app.config.boxes[ci].collapsed = collapsed;
    if collapsed {
        if let Some(bw) = app.boxes.iter_mut().find(|b| b.id == box_id) {
            bw.destroy_rename_edit();
        }
    }
    save_config(&app.config);
    app.relayout_all_boxes(true);
}

pub fn toggle_box_view_mode(app: &mut AppState, box_id: u32) {
    let Some(ci) = app.config.boxes.iter().position(|c| c.id == box_id) else { return };
    let next = match app.config.boxes[ci].view {
        ViewMode::Icons => ViewMode::List,
        ViewMode::List => ViewMode::Icons,
    };
    app.config.boxes[ci].view = next;
    save_config(&app.config);
    app.relayout_all_boxes(true);
    if let Some(bw) = app.boxes.iter().find(|b| b.id == box_id) {
        bw.invalidate();
    }
}

unsafe fn handle_rbutton_up(app: &mut AppState, box_id: u32, cx: i32, cy: i32) {
    let Some(bi) = app.boxes.iter().position(|b| b.id == box_id) else { return };
    let Some(ci) = app.config.boxes.iter().position(|c| c.id == box_id) else { return };
    let hwnd = app.boxes[bi].hwnd;
    let mut rc = RECT::default();
    GetClientRect(hwnd, &mut rc);
    let collapsed = app.config.boxes[ci].collapsed;
    let view = app.config.boxes[ci].view;
    let hit = app.boxes[bi].hit_item(cx, cy, rc.width(), rc.height(), collapsed, view);
    let mut pt = POINT { x: cx, y: cy };
    ClientToScreen(hwnd, &mut pt);

    if let Some(pos) = hit {
        app.boxes[bi].selected_item = Some(pos);
        app.boxes[bi].invalidate();
        let it_idx = app.boxes[bi].item_indices[pos];
        show_item_context_menu(app, hwnd, box_id, it_idx, pt);
    } else {
        show_box_context_menu(app, hwnd, box_id, pt);
    }
}

unsafe fn show_item_context_menu(app: &mut AppState, hwnd: HWND, cur_box_id: u32, it_idx: usize, pt: POINT) {
    let Some(item) = app.items.get(it_idx).cloned() else { return };
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    const CMD_OPEN: usize = 1;
    const CMD_ADMIN: usize = 2;
    const CMD_REVEAL: usize = 3;
    const CMD_COPY: usize = 4;
    const CMD_PROPS: usize = 5;
    const CMD_RECYCLE: usize = 6;
    const CMD_MOVE_BASE: usize = 1000;

    AppendMenuW(menu, MF_STRING, CMD_OPEN, to_wide_null("打开").as_ptr());
    if matches!(item.ext_lower.as_str(), "exe" | "lnk" | "bat" | "cmd" | "msi") {
        AppendMenuW(menu, MF_STRING, CMD_ADMIN, to_wide_null("以管理员身份运行").as_ptr());
    }
    AppendMenuW(menu, MF_STRING, CMD_REVEAL, to_wide_null("打开文件所在位置").as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_COPY, to_wide_null("复制路径").as_ptr());

    if !item.is_download {
        let sub = CreatePopupMenu();
        if !sub.is_null() {
            for c in &app.config.boxes {
                if c.id == cur_box_id || c.source != BoxSource::Desktop {
                    continue;
                }
                AppendMenuW(sub, MF_STRING, CMD_MOVE_BASE + c.id as usize, to_wide_null(&c.title).as_ptr());
            }
            AppendMenuW(menu, MF_SEPARATOR, 0, core::ptr::null());
            AppendMenuW(menu, MF_POPUP, sub as usize, to_wide_null("移动到盒子").as_ptr());
        }
    }

    AppendMenuW(menu, MF_SEPARATOR, 0, core::ptr::null());
    AppendMenuW(menu, MF_STRING, CMD_PROPS, to_wide_null("属性").as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_RECYCLE, to_wide_null("移入回收站").as_ptr());

    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY, pt.x, pt.y, 0, hwnd, core::ptr::null());
    DestroyMenu(menu);

    let c = cmd as usize;
    if c == CMD_OPEN {
        launch_item(&item);
    } else if c == CMD_ADMIN {
        ShellExecuteW(
            core::ptr::null_mut(),
            to_wide_null("runas").as_ptr(),
            to_wide_null(&item.full_path).as_ptr(),
            core::ptr::null(),
            core::ptr::null(),
            SW_SHOWNORMAL,
        );
    } else if c == CMD_REVEAL {
        let mut arg = alloc::string::String::from("/select,\"");
        arg.push_str(&item.full_path);
        arg.push('"');
        ShellExecuteW(
            core::ptr::null_mut(),
            to_wide_null("open").as_ptr(),
            to_wide_null("explorer.exe").as_ptr(),
            to_wide_null(&arg).as_ptr(),
            core::ptr::null(),
            SW_SHOWNORMAL,
        );
    } else if c == CMD_COPY {
        copy_text_to_clipboard(hwnd, &item.full_path);
    } else if c == CMD_PROPS {
        let verb = to_wide_null("properties");
        let path = to_wide_null(&item.full_path);
        let mut sei: SHELLEXECUTEINFOW = core::mem::zeroed();
        sei.cbSize = core::mem::size_of::<SHELLEXECUTEINFOW>() as DWORD;
        sei.fMask = SEE_MASK_INVOKEIDLIST;
        sei.hwnd = hwnd;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = path.as_ptr();
        sei.nShow = SW_SHOW;
        ShellExecuteExW(&mut sei);
    } else if c == CMD_RECYCLE {
        let mut pfrom = to_wide(&item.full_path);
        pfrom.push(0);
        pfrom.push(0);
        let mut op: SHFILEOPSTRUCTW = core::mem::zeroed();
        op.hwnd = hwnd;
        op.wFunc = FO_DELETE;
        op.pFrom = pfrom.as_ptr();
        op.fFlags = FOF_ALLOWUNDO;
        if SHFileOperationW(&mut op) == 0 && op.fAnyOperationsAborted == 0 {
            app.refresh_desktop();
        }
    } else if c >= CMD_MOVE_BASE {
        let dst_id = (c - CMD_MOVE_BASE) as u32;
        app.move_item_to_box(&item.file_name_lower, dst_id);
    }
}

unsafe fn show_box_context_menu(app: &mut AppState, hwnd: HWND, box_id: u32, pt: POINT) {
    let Some(ci) = app.config.boxes.iter().position(|c| c.id == box_id) else { return };
    let collapsed = app.config.boxes[ci].collapsed;
    let sort = app.config.boxes[ci].sort;
    let view = app.config.boxes[ci].view;
    let col = app.config.boxes[ci].column;
    let source = app.config.boxes[ci].source;
    let can_delete = source == BoxSource::Desktop
        && app.config.boxes.iter().filter(|b| b.source == BoxSource::Desktop).count() > 1;

    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    const CMD_VIEW: usize = 9;
    const CMD_RENAME: usize = 10;
    const CMD_COLLAPSE: usize = 11;
    const CMD_NEW_BOX: usize = 12;
    const CMD_DEL_BOX: usize = 13;
    const CMD_MOVE_UP: usize = 14;
    const CMD_MOVE_DOWN: usize = 15;
    const CMD_SWITCH_COL: usize = 16;
    const CMD_OPEN_DL: usize = 17;
    const CMD_SORT_NAME: usize = 20;
    const CMD_SORT_MOD: usize = 21;
    const CMD_SORT_KIND: usize = 22;
    const CMD_REFRESH: usize = 30;
    const CMD_RESET_LAYOUT: usize = 31;
    const CMD_PAUSE: usize = 98;

    AppendMenuW(
        menu,
        MF_STRING,
        CMD_VIEW,
        to_wide_null(if view == ViewMode::Icons { "切换为文件列表样式" } else { "切换为图标样式" }).as_ptr(),
    );
    AppendMenuW(
        menu,
        MF_STRING,
        CMD_COLLAPSE,
        to_wide_null(if collapsed { "展开此盒子" } else { "折叠此盒子" }).as_ptr(),
    );
    AppendMenuW(menu, MF_STRING, CMD_RENAME, to_wide_null("重命名此盒子").as_ptr());

    let sort_menu = CreatePopupMenu();
    if !sort_menu.is_null() {
        AppendMenuW(sort_menu, MF_STRING | if sort == SortMode::Name { MF_CHECKED } else { 0 }, CMD_SORT_NAME, to_wide_null("按名称").as_ptr());
        AppendMenuW(sort_menu, MF_STRING | if sort == SortMode::Modified { MF_CHECKED } else { 0 }, CMD_SORT_MOD, to_wide_null("按修改时间").as_ptr());
        AppendMenuW(sort_menu, MF_STRING | if sort == SortMode::Kind { MF_CHECKED } else { 0 }, CMD_SORT_KIND, to_wide_null("按类型").as_ptr());
        AppendMenuW(menu, MF_POPUP, sort_menu as usize, to_wide_null("排序方式").as_ptr());
    }

    let pos_menu = CreatePopupMenu();
    if !pos_menu.is_null() {
        AppendMenuW(pos_menu, MF_STRING, CMD_MOVE_UP, to_wide_null("上移一位").as_ptr());
        AppendMenuW(pos_menu, MF_STRING, CMD_MOVE_DOWN, to_wide_null("下移一位").as_ptr());
        AppendMenuW(
            pos_menu,
            MF_STRING,
            CMD_SWITCH_COL,
            to_wide_null(if col == DockColumn::Left { "移到右侧栏" } else { "移到左侧栏" }).as_ptr(),
        );
        AppendMenuW(menu, MF_POPUP, pos_menu as usize, to_wide_null("调整位置").as_ptr());
    }

    AppendMenuW(menu, MF_SEPARATOR, 0, core::ptr::null());
    if source == BoxSource::Downloads {
        AppendMenuW(menu, MF_STRING, CMD_OPEN_DL, to_wide_null("打开下载文件夹 (D:\\Downloads)").as_ptr());
    }
    AppendMenuW(menu, MF_STRING, CMD_NEW_BOX, to_wide_null("新建桌面盒子").as_ptr());
    if can_delete {
        AppendMenuW(menu, MF_STRING, CMD_DEL_BOX, to_wide_null("移除此盒子（不删文件）").as_ptr());
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, core::ptr::null());
    AppendMenuW(menu, MF_STRING, CMD_REFRESH, to_wide_null("刷新桌面与最近下载").as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_RESET_LAYOUT, to_wide_null("恢复默认排布").as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_PAUSE, to_wide_null("暂停并恢复原桌面（保留托盘）").as_ptr());

    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY, pt.x, pt.y, 0, hwnd, core::ptr::null());
    DestroyMenu(menu);

    match cmd as usize {
        CMD_VIEW => toggle_box_view_mode(app, box_id),
        CMD_COLLAPSE => toggle_box_collapse(app, box_id),
        CMD_RENAME => begin_inline_rename(app, box_id),
        CMD_SORT_NAME => app.set_box_sort(box_id, SortMode::Name),
        CMD_SORT_MOD => app.set_box_sort(box_id, SortMode::Modified),
        CMD_SORT_KIND => app.set_box_sort(box_id, SortMode::Kind),
        CMD_MOVE_UP => app.shift_box_order(box_id, -1),
        CMD_MOVE_DOWN => app.shift_box_order(box_id, 1),
        CMD_SWITCH_COL => app.switch_box_column(box_id),
        CMD_OPEN_DL => {
            let dl = crate::desktop::downloads_dir();
            ShellExecuteW(core::ptr::null_mut(), to_wide_null("open").as_ptr(), to_wide_null(&dl).as_ptr(), core::ptr::null(), core::ptr::null(), SW_SHOWNORMAL);
        }
        CMD_NEW_BOX => app.create_new_box(),
        CMD_DEL_BOX => app.remove_box(box_id),
        CMD_REFRESH => app.refresh_desktop(),
        CMD_RESET_LAYOUT => app.reset_default_layout(),
        CMD_PAUSE => app.pause_to_native_desktop(),
        _ => {}
    }
}

pub fn launch_item(item: &DesktopItem) {
    unsafe {
        let dir = match item.full_path.rfind('\\') {
            Some(i) => &item.full_path[..i],
            None => "",
        };
        let op = to_wide_null("open");
        let file = to_wide_null(&item.full_path);
        let wd = if dir.is_empty() { alloc::vec![0u16] } else { to_wide_null(dir) };
        ShellExecuteW(
            core::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            core::ptr::null(),
            if dir.is_empty() { core::ptr::null() } else { wd.as_ptr() },
            SW_SHOWNORMAL,
        );
    }
}

fn copy_text_to_clipboard(hwnd: HWND, text: &str) {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let w = to_wide_null(text);
        let bytes = w.len() * 2;
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if !hmem.is_null() {
            let dst = GlobalLock(hmem) as *mut u16;
            if !dst.is_null() {
                core::ptr::copy_nonoverlapping(w.as_ptr(), dst, w.len());
                GlobalUnlock(hmem);
                SetClipboardData(CF_UNICODETEXT, hmem);
            } else {
                GlobalFree(hmem);
            }
        }
        CloseClipboard();
    }
}
