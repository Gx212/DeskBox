//! Central DeskBox v2 application controller:
//! - Mathematical zero-overlap docked bento layout engine (auto-sized to display all items)
//! - Atomic DeferWindowPos animation updates (eliminates Win11 Acrylic flicker!)
//! - Pause-to-native-desktop mode that keeps the tray icon resident for 1-click resume
//! - Real-time Desktop + D:\Downloads (last 24h) monitoring & dual Icon/List view modes

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::ptr;

use crate::box_win::{
    create_box_hwnd, register_box_classes, BoxWindow, DragMode, GHOST_CLASS_NAME,
};
use crate::config::{
    default_boxes, is_autostart_enabled, load_config, primary_work_area_and_dpi, save_config,
    set_autostart, AppConfig, BoxCategory, BoxConfig, BoxSource, DockColumn, SortMode, ViewMode,
};
use crate::desktop::{
    are_desktop_icons_visible, downloads_dir, find_desktop_windows, mark_active_icons_hidden,
    public_desktop_dir, restore_native_desktop, scan_desktop_items, set_desktop_icons_visible,
    sort_item_indices, user_desktop_dir, DesktopItem, DesktopWatcher, WM_APP_REFRESH_DESKTOP,
};
use crate::ffi::*;
use crate::gfx::SoftRenderer;
use crate::icons::IconCache;
use crate::rt::*;
use crate::theme::*;
use crate::tray::{TrayIcon, WM_APP_TRAY};

pub const HOST_CLASS_NAME: &str = "DeskBox_HostController_v1";
pub const RESTORE_MSG_NAME: &str = "DeskBox_RestoreAndExit_v1";
pub const WM_APP_SHOW_ALL: UINT = WM_APP + 2;

const TIMER_ANIM: usize = 1;
const HOTKEY_TOGGLE: i32 = 1;

static mut APP_PTR: *mut AppState = ptr::null_mut();

pub unsafe fn set_global_app(ptr: *mut AppState) {
    APP_PTR = ptr;
}

pub unsafe fn with_app<F: FnOnce(&mut AppState)>(f: F) {
    if !APP_PTR.is_null() {
        f(&mut *APP_PTR);
    }
}

pub struct AppState {
    pub hinstance: HINSTANCE,
    pub host_hwnd: HWND,
    pub progman: HWND,
    pub taskbar_created_msg: UINT,
    pub restore_msg: UINT,

    pub gfx: SoftRenderer,

    pub config: AppConfig,
    pub items: Vec<DesktopItem>,
    pub icons: IconCache,
    pub boxes: Vec<BoxWindow>,
    pub tray: TrayIcon,
    pub watcher: Option<DesktopWatcher>,

    anim_running: bool,
    last_tick_ms: u64,

    // Cross-box item drag state & translucent floating ghost card.
    pub drag_item_idx: Option<usize>,
    pub drag_src_box: u32,
    pub drag_hover_box: Option<u32>,
    ghost_hwnd: HWND,
    ghost_label: Vec<u16>,
    ghost_w: i32,
    ghost_h: i32,
    ghost_dpi: u32,
}

impl AppState {
    pub fn init(hinstance: HINSTANCE) -> Option<Box<Self>> {
        unsafe {
            register_host_class(hinstance);
            register_box_classes(hinstance);

            let host_cls = to_wide_null(HOST_CLASS_NAME);
            let host_hwnd = CreateWindowExW(
                0,
                host_cls.as_ptr(),
                to_wide_null("DeskBox Host").as_ptr(),
                0,
                0,
                0,
                0,
                0,
                -3isize as HWND,
                ptr::null_mut(),
                hinstance,
                ptr::null_mut(),
            );
            if host_hwnd.is_null() {
                return None;
            }

            let (_, dpi) = primary_work_area_and_dpi();
            let mut config = load_config();
            config.paused = false;

            if !config.has_saved_orig {
                config.orig_icons_visible = are_desktop_icons_visible().unwrap_or(true);
                config.has_saved_orig = true;
                save_config(&config);
            }

            let _ = set_desktop_icons_visible(false);
            mark_active_icons_hidden();

            let dh = find_desktop_windows();
            let taskbar_created_msg = RegisterWindowMessageW(to_wide_null("TaskbarCreated").as_ptr());
            let restore_msg = RegisterWindowMessageW(to_wide_null(RESTORE_MSG_NAME).as_ptr());

            let _ = RegisterHotKey(host_hwnd, HOTKEY_TOGGLE, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, b'H' as UINT);

            let mut tray = TrayIcon::new(host_hwnd);
            tray.add();

            let ghost_w = ((92.0 * (dpi as f32 / 96.0)) + 0.5) as i32;
            let ghost_h = ((92.0 * (dpi as f32 / 96.0)) + 0.5) as i32;
            let ghost_hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | 0x0000_0020,
                to_wide_null(GHOST_CLASS_NAME).as_ptr(),
                to_wide_null("DeskBox Ghost").as_ptr(),
                WS_POPUP,
                0,
                0,
                ghost_w,
                ghost_h,
                ptr::null_mut(),
                ptr::null_mut(),
                hinstance,
                ptr::null_mut(),
            );
            if !ghost_hwnd.is_null() {
                let corner: u32 = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(ghost_hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&corner as *const u32).cast(), 4);
                let no_border: u32 = DWMWA_COLOR_NONE;
                let _ = DwmSetWindowAttribute(ghost_hwnd, DWMWA_BORDER_COLOR, (&no_border as *const u32).cast(), 4);
                let margins = MARGINS { cxLeftWidth: -1, cxRightWidth: -1, cyTopHeight: -1, cyBottomHeight: -1 };
                let _ = DwmExtendFrameIntoClientArea(ghost_hwnd, &margins);
                apply_acrylic_backdrop(ghost_hwnd, 0xB0_241D18, true);
            }

            let mut app = Box::new(Self {
                hinstance,
                host_hwnd,
                progman: dh.progman,
                taskbar_created_msg,
                restore_msg,
                gfx: SoftRenderer::new(dpi),
                config,
                items: Vec::new(),
                icons: IconCache::new(),
                boxes: Vec::new(),
                tray,
                watcher: None,
                anim_running: false,
                last_tick_ms: GetTickCount64(),
                drag_item_idx: None,
                drag_src_box: 0,
                drag_hover_box: None,
                ghost_hwnd,
                ghost_label: Vec::new(),
                ghost_w,
                ghost_h,
                ghost_dpi: dpi,
            });

            let raw_app = &mut *app as *mut AppState;
            set_global_app(raw_app);

            app.spawn_all_boxes(dpi);
            app.refresh_desktop();
            app.watcher = DesktopWatcher::start(host_hwnd);

            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            Some(app)
        }
    }

    pub fn spawn_all_boxes(&mut self, fallback_dpi: u32) {
        let cfgs = self.config.boxes.clone();
        for cfg in cfgs {
            let hwnd = create_box_hwnd(self.hinstance, self.progman, &cfg);
            if hwnd.is_null() {
                continue;
            }
            let dpi = unsafe {
                let d = GetDpiForWindow(hwnd);
                if d > 0 { d } else { fallback_dpi }
            };
            self.boxes.push(BoxWindow::new(cfg.id, hwnd, dpi, &cfg));
        }
        self.relayout_all_boxes(false);
        self.apply_boxes_visibility();
    }

    pub fn refresh_desktop(&mut self) {
        let mut scanned = scan_desktop_items();
        for it in &mut scanned {
            self.icons.resolve_index(it);
        }
        self.items = scanned;
        self.icons.prune_unused(&self.items);
        self.repartition_items();
    }

    pub fn repartition_items(&mut self) {
        for bw in &mut self.boxes {
            bw.item_indices.clear();
            bw.selected_item = None;
            bw.hover_item = None;
        }

        let dl_box_id = self
            .config
            .boxes
            .iter()
            .find(|b| b.source == BoxSource::Downloads)
            .map(|b| b.id);

        for (idx, item) in self.items.iter().enumerate() {
            let assigned = if item.is_download {
                dl_box_id
            } else {
                self.config
                    .get_assign(&item.file_name_lower)
                    .filter(|&bid| {
                        self.config
                            .boxes
                            .iter()
                            .any(|b| b.id == bid && b.source == BoxSource::Desktop)
                    })
                    .or_else(|| self.config.find_desktop_box_for_category(item.default_cat))
            };

            if let Some(bid) = assigned {
                if let Some(bw) = self.boxes.iter_mut().find(|b| b.id == bid) {
                    bw.item_indices.push(idx);
                }
            }
        }

        for bw in &mut self.boxes {
            if let Some(cfg) = self.config.boxes.iter().find(|c| c.id == bw.id) {
                sort_item_indices(&self.items, &mut bw.item_indices, cfg.sort);
                bw.sync_count(bw.item_indices.len());
            }
        }

        let initialized = self.boxes.iter().all(|b| b.geom_initialized);
        self.relayout_all_boxes(initialized);
    }

    /// Mathematically zero-overlap docked layout engine.
    /// Automatically chooses column widths and box heights to show ALL items completely
    /// whenever screen space permits, leaving the center wallpaper wide open.
    pub fn relayout_all_boxes(&mut self, animate: bool) {
        let (work, dpi) = primary_work_area_and_dpi();
        let scale = (dpi as f32) / 96.0;
        let work_w_dip = ((work.right - work.left) as f32) / scale;
        let work_h_dip = ((work.bottom - work.top) as f32) / scale;
        let margin_dip = EDGE_MARGIN as f32;
        let gap_dip = BOX_GAP as f32;
        let avail_h = (work_h_dip - margin_dip * 2.0).max(200.0);

        let left_ids = self.sorted_column_ids(DockColumn::Left);
        let right_ids = self.sorted_column_ids(DockColumn::Right);

        // Compute ideal width for each docked column.
        let left_w_dip = self.compute_column_width_dip(&left_ids, work_w_dip, avail_h, gap_dip, true);
        let right_w_dip = self.compute_column_width_dip(&right_ids, work_w_dip, avail_h, gap_dip, false);

        let left_x_px = work.left + ((margin_dip * scale) + 0.5) as i32;
        let right_w_px = ((right_w_dip * scale) + 0.5) as i32;
        let right_x_px = work.right - ((margin_dip * scale) + 0.5) as i32 - right_w_px;

        self.layout_column(&left_ids, left_x_px, left_w_dip, work.top, margin_dip, gap_dip, avail_h, scale, animate);
        self.layout_column(&right_ids, right_x_px, right_w_dip, work.top, margin_dip, gap_dip, avail_h, scale, animate);

        if animate {
            self.ensure_anim_timer();
        } else {
            self.apply_all_box_rects(true);
            for bw in &self.boxes {
                bw.invalidate();
            }
        }
    }

    fn sorted_column_ids(&self, col: DockColumn) -> Vec<u32> {
        let mut pairs: Vec<(u32, u32)> = self
            .config
            .boxes
            .iter()
            .filter(|b| b.column == col)
            .map(|b| (b.order, b.id))
            .collect();
        pairs.sort_by_key(|&(ord, id)| (ord, id));
        pairs.into_iter().map(|(_, id)| id).collect()
    }

    fn compute_column_width_dip(
        &self,
        ids: &[u32],
        work_w_dip: f32,
        avail_h_dip: f32,
        gap_dip: f32,
        is_left: bool,
    ) -> f32 {
        if ids.is_empty() {
            return 300.0;
        }
        let max_icon_count = ids
            .iter()
            .filter_map(|&id| {
                let c = self.config.boxes.iter().find(|c| c.id == id)?;
                if c.collapsed || c.view != ViewMode::Icons {
                    return None;
                }
                self.boxes.iter().find(|b| b.id == id).map(|b| b.item_indices.len())
            })
            .max()
            .unwrap_or(0);

        let has_downloads = ids.iter().any(|&id| {
            self.config
                .boxes
                .iter()
                .any(|c| c.id == id && c.source == BoxSource::Downloads)
        });

        let mut icon_cols = if is_left {
            if max_icon_count >= 32 && work_w_dip >= 1500.0 {
                5
            } else if max_icon_count >= 16 && work_w_dip >= 1150.0 {
                4
            } else {
                3
            }
        } else if max_icon_count >= 12 && work_w_dip >= 1350.0 {
            4
        } else {
            3
        };

        // If column still overflows vertically, widen by 1 icon column automatically when screen allows.
        let max_allowed_cols = if work_w_dip >= 1600.0 { 5 } else { 4 };
        while icon_cols < max_allowed_cols {
            let w_test = CONTENT_PAD_X * 2.0 + (icon_cols as f32) * CELL_WIDTH;
            let total_h = self.estimate_column_height_dip(ids, w_test, gap_dip);
            if total_h <= avail_h_dip {
                break;
            }
            icon_cols += 1;
        }

        let base_w = if max_icon_count > 0 {
            CONTENT_PAD_X * 2.0 + (icon_cols as f32) * CELL_WIDTH
        } else {
            304.0
        };
        let min_w = if has_downloads { 316.0 } else { 284.0 };
        base_w.max(min_w).min((work_w_dip * 0.42).max(260.0))
    }

    fn ideal_box_height_dip(&self, box_id: u32, col_w_dip: f32) -> (f32, bool) {
        let Some(cfg) = self.config.boxes.iter().find(|c| c.id == box_id) else {
            return (HEADER_HEIGHT, true);
        };
        let count = self
            .boxes
            .iter()
            .find(|b| b.id == box_id)
            .map_or(0, |b| b.item_indices.len());

        if cfg.collapsed {
            return (HEADER_HEIGHT, true);
        }
        if count == 0 {
            return (HEADER_HEIGHT + EMPTY_BODY_HEIGHT, true);
        }
        let h = match cfg.view {
            ViewMode::Icons => {
                let inner = (col_w_dip - CONTENT_PAD_X * 2.0).max(CELL_WIDTH);
                let cols = ((inner / CELL_WIDTH) as usize).max(1);
                let rows = (count + cols - 1) / cols;
                HEADER_HEIGHT + CONTENT_PAD_TOP + (rows as f32) * CELL_HEIGHT + CONTENT_PAD_BOTTOM
            }
            ViewMode::List => HEADER_HEIGHT + LIST_PAD_Y * 2.0 + (count as f32) * LIST_ROW_HEIGHT,
        };
        (h, false)
    }

    fn estimate_column_height_dip(&self, ids: &[u32], col_w_dip: f32, gap_dip: f32) -> f32 {
        if ids.is_empty() {
            return 0.0;
        }
        let mut total = gap_dip * ((ids.len() - 1) as f32);
        for &id in ids {
            total += self.ideal_box_height_dip(id, col_w_dip).0;
        }
        total
    }

    #[allow(clippy::too_many_arguments)]
    fn layout_column(
        &mut self,
        ids: &[u32],
        col_x_px: i32,
        col_w_dip: f32,
        work_top: i32,
        margin_dip: f32,
        gap_dip: f32,
        avail_h_dip: f32,
        scale: f32,
        animate: bool,
    ) {
        if ids.is_empty() {
            return;
        }
        let mut ideals: Vec<(f32, bool)> = ids
            .iter()
            .map(|&id| self.ideal_box_height_dip(id, col_w_dip))
            .collect();
        let gaps_total = gap_dip * ((ids.len() - 1) as f32);
        let sum_ideal: f32 = ideals.iter().map(|&(h, _)| h).sum();

        let mut final_hs: Vec<f32> = ideals.iter().map(|&(h, _)| h).collect();

        // Only shrink tall flexible boxes if total column height exceeds monitor work area.
        if sum_ideal + gaps_total > avail_h_dip {
            let mut remaining = (avail_h_dip - gaps_total).max(ids.len() as f32 * HEADER_HEIGHT);
            let mut fixed_sum = 0.0f32;
            let mut flex_indices: Vec<usize> = Vec::new();
            for (i, &(h, is_fixed)) in ideals.iter().enumerate() {
                if is_fixed {
                    fixed_sum += h;
                } else {
                    flex_indices.push(i);
                }
            }
            remaining = (remaining - fixed_sum).max(0.0);
            // Water-filling: keep small boxes at full natural height first, cap only the tallest!
            let mut pending = flex_indices.clone();
            while !pending.is_empty() {
                let fair = remaining / (pending.len() as f32);
                let mut satisfied_any = false;
                let mut next_pending = Vec::new();
                for &idx in &pending {
                    let ih = ideals[idx].0;
                    if ih <= fair {
                        final_hs[idx] = ih;
                        remaining -= ih;
                        satisfied_any = true;
                    } else {
                        next_pending.push(idx);
                    }
                }
                if !satisfied_any {
                    for &idx in &next_pending {
                        final_hs[idx] = fair.max(MIN_BOX_HEIGHT);
                    }
                    break;
                }
                pending = next_pending;
            }
            let _ = &mut ideals;
        }

        let col_w_px = ((col_w_dip * scale) + 0.5) as i32;
        let mut cur_y_dip = margin_dip;
        for (i, &id) in ids.iter().enumerate() {
            let h_dip = final_hs[i];
            let y_px = work_top + ((cur_y_dip * scale) + 0.5) as i32;
            let h_px = ((h_dip * scale) + 0.5) as i32;
            if let (Some(bw), Some(cfg)) = (
                self.boxes.iter_mut().find(|b| b.id == id),
                self.config.boxes.iter().find(|c| c.id == id),
            ) {
                bw.target_x = col_x_px as f32;
                bw.target_y = y_px as f32;
                bw.target_w = col_w_px as f32;
                bw.target_h = h_px as f32;
                if !animate || !bw.geom_initialized {
                    bw.cur_x = bw.target_x;
                    bw.cur_y = bw.target_y;
                    bw.cur_w = bw.target_w;
                    bw.cur_h = bw.target_h;
                    bw.geom_initialized = true;
                }
                bw.recompute_scroll(col_w_px, h_px, cfg.collapsed, cfg.view);
            }
            cur_y_dip += h_dip + gap_dip;
        }
    }

    /// Apply all box window geometries atomically in ONE compositor transaction (zero tearing/overlap!).
    fn apply_all_box_rects(&self, include_zorder_bottom: bool) {
        if self.boxes.is_empty() {
            return;
        }
        unsafe {
            let flags_base = SWP_NOACTIVATE
                | SWP_NOCOPYBITS
                | if include_zorder_bottom { 0 } else { SWP_NOZORDER };
            let insert_after = if include_zorder_bottom { HWND_BOTTOM } else { ptr::null_mut() };
            let mut hdwp = BeginDeferWindowPos(self.boxes.len() as i32);
            if !hdwp.is_null() {
                for bw in &self.boxes {
                    hdwp = DeferWindowPos(
                        hdwp,
                        bw.hwnd,
                        insert_after,
                        (bw.cur_x + 0.5) as i32,
                        (bw.cur_y + 0.5) as i32,
                        (bw.cur_w + 0.5).max(1.0) as i32,
                        (bw.cur_h + 0.5).max(24.0) as i32,
                        flags_base,
                    );
                    if hdwp.is_null() {
                        break;
                    }
                }
                if !hdwp.is_null() {
                    let _ = EndDeferWindowPos(hdwp);
                    return;
                }
            }
            // Fallback if DeferWindowPos allocation fails.
            for bw in &self.boxes {
                SetWindowPos(
                    bw.hwnd,
                    insert_after,
                    (bw.cur_x + 0.5) as i32,
                    (bw.cur_y + 0.5) as i32,
                    (bw.cur_w + 0.5).max(1.0) as i32,
                    (bw.cur_h + 0.5).max(24.0) as i32,
                    flags_base,
                );
            }
        }
    }

    pub fn move_item_to_box(&mut self, file_lower: &str, dst_box_id: u32) {
        if !self
            .config
            .boxes
            .iter()
            .any(|b| b.id == dst_box_id && b.source == BoxSource::Desktop)
        {
            return;
        }
        self.config.set_assign(file_lower, dst_box_id);
        save_config(&self.config);
        self.repartition_items();
    }

    pub fn set_box_sort(&mut self, box_id: u32, mode: SortMode) {
        if let Some(cfg) = self.config.boxes.iter_mut().find(|c| c.id == box_id) {
            cfg.sort = mode;
            save_config(&self.config);
        }
        if let Some(bw) = self.boxes.iter_mut().find(|b| b.id == box_id) {
            sort_item_indices(&self.items, &mut bw.item_indices, mode);
            bw.invalidate();
        }
    }

    pub fn set_all_view_modes(&mut self, mode: ViewMode) {
        for c in &mut self.config.boxes {
            c.view = mode;
        }
        save_config(&self.config);
        self.relayout_all_boxes(true);
        for bw in &self.boxes {
            bw.invalidate();
        }
    }

    pub fn shift_box_order(&mut self, box_id: u32, delta: i32) {
        let Some(col) = self.config.boxes.iter().find(|c| c.id == box_id).map(|c| c.column) else {
            return;
        };
        let mut ids = self.sorted_column_ids(col);
        let Some(pos) = ids.iter().position(|&id| id == box_id) else { return };
        let new_pos = (pos as i32 + delta).clamp(0, (ids.len() - 1) as i32) as usize;
        if new_pos == pos {
            return;
        }
        ids.swap(pos, new_pos);
        for (i, id) in ids.into_iter().enumerate() {
            if let Some(c) = self.config.boxes.iter_mut().find(|c| c.id == id) {
                c.order = i as u32;
            }
        }
        save_config(&self.config);
        self.relayout_all_boxes(true);
    }

    pub fn switch_box_column(&mut self, box_id: u32) {
        let Some(cur_col) = self.config.boxes.iter().find(|c| c.id == box_id).map(|c| c.column) else {
            return;
        };
        let target_col = if cur_col == DockColumn::Left {
            DockColumn::Right
        } else {
            DockColumn::Left
        };
        let next_ord = self.sorted_column_ids(target_col).len() as u32;
        if let Some(c) = self.config.boxes.iter_mut().find(|c| c.id == box_id) {
            c.column = target_col;
            c.order = next_ord;
        }
        self.normalize_orders(cur_col);
        self.normalize_orders(target_col);
        save_config(&self.config);
        self.relayout_all_boxes(true);
    }

    fn normalize_orders(&mut self, col: DockColumn) {
        let ids = self.sorted_column_ids(col);
        for (i, id) in ids.into_iter().enumerate() {
            if let Some(c) = self.config.boxes.iter_mut().find(|c| c.id == id) {
                c.order = i as u32;
            }
        }
    }

    pub fn create_new_box(&mut self) {
        let (_, dpi) = primary_work_area_and_dpi();
        let id = self.config.next_box_id;
        self.config.next_box_id += 1;
        let next_ord = self.sorted_column_ids(DockColumn::Right).len() as u32;

        let mut title = String::from("新建盒子 ");
        push_u64(&mut title, id as u64);

        let cfg = BoxConfig {
            id,
            title,
            category: BoxCategory::Custom,
            column: DockColumn::Right,
            order: next_ord,
            collapsed: false,
            sort: SortMode::Name,
            view: ViewMode::Icons,
            source: BoxSource::Desktop,
        };
        let hwnd = create_box_hwnd(self.hinstance, self.progman, &cfg);
        if hwnd.is_null() {
            return;
        }
        let bw = BoxWindow::new(id, hwnd, dpi, &cfg);
        self.config.boxes.push(cfg);
        self.boxes.push(bw);
        save_config(&self.config);
        self.relayout_all_boxes(false);
        self.apply_boxes_visibility();
        crate::box_win::begin_inline_rename(self, id);
    }

    pub fn remove_box(&mut self, box_id: u32) {
        let Some(cfg) = self.config.boxes.iter().find(|c| c.id == box_id).cloned() else { return };
        if cfg.source != BoxSource::Desktop {
            return;
        }
        if self.config.boxes.iter().filter(|b| b.source == BoxSource::Desktop).count() <= 1 {
            return;
        }
        if let Some(pos) = self.boxes.iter().position(|b| b.id == box_id) {
            let mut bw = self.boxes.remove(pos);
            bw.destroy_rename_edit();
            unsafe { DestroyWindow(bw.hwnd) };
        }
        self.config.boxes.retain(|c| c.id != box_id);
        self.config.remove_assigns_for_box(box_id);
        self.normalize_orders(cfg.column);
        save_config(&self.config);
        self.repartition_items();
    }

    pub fn reset_default_layout(&mut self) {
        let (_, dpi) = primary_work_area_and_dpi();
        for mut bw in self.boxes.drain(..) {
            bw.destroy_rename_edit();
            unsafe { DestroyWindow(bw.hwnd) };
        }
        self.config.boxes = default_boxes();
        self.config.next_box_id = 7;
        self.config.assigns.clear();
        self.config.boxes_hidden = false;
        self.config.paused = false;
        self.tray.set_paused(false);
        let _ = set_desktop_icons_visible(false);
        save_config(&self.config);
        self.spawn_all_boxes(dpi);
        self.repartition_items();
    }

    /// Pause DeskBox: hide all boxes and restore native Windows desktop icons,
    /// while KEEPING the tray icon resident so reopening is 1 click away!
    pub fn pause_to_native_desktop(&mut self) {
        save_config(&self.config);
        self.cancel_drag();
        self.config.paused = true;
        for bw in &self.boxes {
            unsafe { ShowWindow(bw.hwnd, SW_HIDE) };
        }
        let _ = set_desktop_icons_visible(self.config.orig_icons_visible);
        self.tray.set_paused(true);
    }

    pub fn resume_from_pause(&mut self) {
        self.config.paused = false;
        self.config.boxes_hidden = false;
        save_config(&self.config);
        let _ = set_desktop_icons_visible(false);
        mark_active_icons_hidden();
        self.tray.set_paused(false);
        self.refresh_desktop();
        self.apply_boxes_visibility();
    }

    pub fn toggle_all_boxes_visibility(&mut self) {
        if self.config.paused {
            self.resume_from_pause();
            return;
        }
        self.config.boxes_hidden = !self.config.boxes_hidden;
        save_config(&self.config);
        self.apply_boxes_visibility();
    }

    pub fn show_all_boxes(&mut self) {
        if self.config.paused {
            self.resume_from_pause();
            return;
        }
        if self.config.boxes_hidden {
            self.config.boxes_hidden = false;
            save_config(&self.config);
        }
        self.apply_boxes_visibility();
    }

    fn apply_boxes_visibility(&mut self) {
        let hide = self.config.paused || self.config.boxes_hidden;
        for bw in &self.boxes {
            unsafe {
                ShowWindow(bw.hwnd, if hide { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
        }
    }

    pub fn ensure_anim_timer(&mut self) {
        if !self.anim_running {
            unsafe {
                self.last_tick_ms = GetTickCount64();
                SetTimer(self.host_hwnd, TIMER_ANIM, ANIM_FRAME_MS, ptr::null_mut());
            }
            self.anim_running = true;
        }
    }

    pub fn tick_animations(&mut self) {
        let now = unsafe { GetTickCount64() };
        let dt = (((now.saturating_sub(self.last_tick_ms)) as f32) / 1000.0).clamp(0.004, 0.05);
        self.last_tick_ms = now;

        let mut any_active = false;
        let mut any_geom = false;
        for bw in &mut self.boxes {
            let collapsed = self
                .config
                .boxes
                .iter()
                .find(|c| c.id == bw.id)
                .map_or(false, |c| c.collapsed);
            let (act, gm) = bw.tick(dt, collapsed);
            if act {
                any_active = true;
            }
            if gm {
                any_geom = true;
            }
        }
        if any_geom {
            // Move/resize ALL boxes together in one atomic transaction without touching Z-order!
            self.apply_all_box_rects(false);
        }
        if !any_active {
            unsafe { KillTimer(self.host_hwnd, TIMER_ANIM) };
            self.anim_running = false;
        }
    }

    // -----------------------------------------------------------------------
    // Cross-box item drag & translucent floating ghost card
    // -----------------------------------------------------------------------

    pub fn begin_item_drag(&mut self, src_box_id: u32, item_idx: usize, pt_scr: POINT) {
        let Some(item) = self.items.get(item_idx) else { return };
        self.drag_item_idx = Some(item_idx);
        self.drag_src_box = src_box_id;
        self.drag_hover_box = Some(src_box_id);
        self.ghost_label = item.display_u16.clone();

        if !self.ghost_hwnd.is_null() {
            unsafe {
                SetWindowPos(
                    self.ghost_hwnd,
                    -1isize as HWND,
                    pt_scr.x - self.ghost_w / 2,
                    pt_scr.y - self.ghost_h / 2,
                    self.ghost_w,
                    self.ghost_h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
                InvalidateRect(self.ghost_hwnd, ptr::null(), FALSE);
            }
        }
        self.update_item_drag(pt_scr);
    }

    pub fn update_item_drag(&mut self, pt_scr: POINT) {
        if self.drag_item_idx.is_none() {
            return;
        }
        unsafe {
            if !self.ghost_hwnd.is_null() {
                SetWindowPos(
                    self.ghost_hwnd,
                    ptr::null_mut(),
                    pt_scr.x - self.ghost_w / 2,
                    pt_scr.y - self.ghost_h / 2,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
        let mut target: Option<u32> = None;
        for bw in &self.boxes {
            if !self.config.boxes_hidden && !self.config.paused {
                let is_desktop_box = self
                    .config
                    .boxes
                    .iter()
                    .any(|c| c.id == bw.id && c.source == BoxSource::Desktop);
                if !is_desktop_box {
                    continue;
                }
                let mut rc = RECT::default();
                unsafe { GetWindowRect(bw.hwnd, &mut rc) };
                if rc.contains(pt_scr.x, pt_scr.y) {
                    target = Some(bw.id);
                    break;
                }
            }
        }
        if target != self.drag_hover_box {
            self.drag_hover_box = target;
            for bw in &mut self.boxes {
                let hi = target == Some(bw.id) && bw.id != self.drag_src_box;
                if bw.drop_highlight != hi {
                    bw.drop_highlight = hi;
                    bw.invalidate();
                }
            }
            self.ensure_anim_timer();
        }
    }

    pub fn finish_item_drag(&mut self, pt_scr: POINT) {
        let Some(item_idx) = self.drag_item_idx.take() else { return };
        self.update_item_drag(pt_scr);
        let dst = self.drag_hover_box.take();
        let src = self.drag_src_box;
        self.hide_ghost();
        for bw in &mut self.boxes {
            bw.drop_highlight = false;
            bw.invalidate();
        }
        self.ensure_anim_timer();

        if let Some(dst_id) = dst {
            if dst_id != src {
                if let Some(item) = self.items.get(item_idx).cloned() {
                    self.move_item_to_box(&item.file_name_lower, dst_id);
                }
            }
        }
    }

    pub fn cancel_drag(&mut self) {
        self.drag_item_idx = None;
        self.drag_hover_box = None;
        self.hide_ghost();
        for bw in &mut self.boxes {
            bw.drag_mode = DragMode::None;
            bw.drop_highlight = false;
            bw.invalidate();
        }
        unsafe { ReleaseCapture() };
        self.ensure_anim_timer();
    }

    fn hide_ghost(&mut self) {
        unsafe {
            if !self.ghost_hwnd.is_null() {
                ShowWindow(self.ghost_hwnd, SW_HIDE);
            }
        }
    }

    pub fn paint_ghost(&mut self, dst_hdc: HDC) {
        self.gfx.ensure_fonts(self.ghost_dpi);
        if !self.gfx.begin_frame(self.ghost_w, self.ghost_h) {
            return;
        }
        let s = self.ghost_dpi as f32 / 96.0;
        let w = self.ghost_w as f32;
        let h = self.ghost_h as f32;
        self.gfx.fill_round_rect(0.0, 0.0, w, h, 11.0 * s, Rgba::hex(0x161B24, 0.56));
        if let Some(idx) = self.drag_item_idx {
            if let Some(item) = self.items.get(idx) {
                if item.sys_icon_index >= 0 {
                    if let Some(raw) = self.icons.get_raw(item.sys_icon_index, &item.full_path) {
                        let sz = 40.0 * s;
                        self.gfx.draw_icon(raw, (w - sz) * 0.5, 10.0 * s, sz, sz, 0.96);
                    }
                }
            }
        }
        self.gfx.draw_text(
            &self.ghost_label,
            self.gfx.font_label,
            (4.0 * s) as i32,
            (54.0 * s) as i32,
            (w - 4.0 * s) as i32,
            (h - 4.0 * s) as i32,
            DT_CENTER | DT_WORDBREAK | DT_EDITCONTROL | DT_END_ELLIPSIS | DT_NOPREFIX,
            TEXT_ITEM,
            0.50,
        );
        self.gfx.stroke_round_rect(
            0.75,
            0.75,
            w - 0.75,
            h - 0.75,
            10.25 * s,
            1.4 * s,
            BORDER_DROP_TARGET,
            BORDER_DROP_TARGET,
            BORDER_DROP_TARGET,
        );
        self.gfx.present(dst_hdc, self.ghost_w, self.ghost_h);
    }

    // -----------------------------------------------------------------------
    // Tray menu (keeps tray icon resident on pause!)
    // -----------------------------------------------------------------------

    pub fn show_tray_menu(&mut self) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            const CMD_RESUME: usize = 1;
            const CMD_TOGGLE: usize = 2;
            const CMD_PAUSE: usize = 3;
            const CMD_NEW_BOX: usize = 4;
            const CMD_ALL_ICONS: usize = 5;
            const CMD_ALL_LIST: usize = 6;
            const CMD_AUTO_SORT: usize = 7;
            const CMD_RESET_LAYOUT: usize = 8;
            const CMD_TOGGLE_SYS_ICONS: usize = 9;
            const CMD_OPEN_DESKTOP: usize = 10;
            const CMD_OPEN_DL: usize = 11;
            const CMD_OPEN_RECYCLE: usize = 12;
            const CMD_OPEN_DATA: usize = 13;
            const CMD_AUTOSTART: usize = 14;
            const CMD_REFRESH: usize = 15;
            const CMD_FULL_EXIT: usize = 99;

            let auto_on = is_autostart_enabled();

            if self.config.paused {
                AppendMenuW(menu, MF_STRING, CMD_RESUME, to_wide_null("启用桌面收纳").as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                AppendMenuW(menu, MF_STRING, CMD_OPEN_DESKTOP, to_wide_null("打开桌面文件夹").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_OPEN_DL, to_wide_null("打开下载文件夹 (D:\\Downloads)").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_OPEN_RECYCLE, to_wide_null("打开回收站").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_OPEN_DATA, to_wide_null("打开配置目录").as_ptr());
                AppendMenuW(menu, MF_STRING | if auto_on { MF_CHECKED } else { 0 }, CMD_AUTOSTART, to_wide_null("开机自启动").as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                AppendMenuW(menu, MF_STRING, CMD_FULL_EXIT, to_wide_null("完全退出程序").as_ptr());
            } else {
                let sys_vis = are_desktop_icons_visible().unwrap_or(false);
                AppendMenuW(
                    menu,
                    MF_STRING,
                    CMD_TOGGLE,
                    to_wide_null(if self.config.boxes_hidden {
                        "显示所有盒子 (Ctrl+Alt+H)"
                    } else {
                        "隐藏所有盒子 (Ctrl+Alt+H)"
                    })
                    .as_ptr(),
                );
                AppendMenuW(menu, MF_STRING, CMD_PAUSE, to_wide_null("暂停并恢复原桌面（保留托盘）").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_REFRESH, to_wide_null("刷新桌面与最近下载").as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                AppendMenuW(menu, MF_STRING, CMD_NEW_BOX, to_wide_null("新建桌面盒子").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_ALL_ICONS, to_wide_null("全部切换为图标样式").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_ALL_LIST, to_wide_null("全部切换为列表样式").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_AUTO_SORT, to_wide_null("重新自动归类").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_RESET_LAYOUT, to_wide_null("恢复默认排布").as_ptr());
                AppendMenuW(
                    menu,
                    MF_STRING | if sys_vis { MF_CHECKED } else { 0 },
                    CMD_TOGGLE_SYS_ICONS,
                    to_wide_null("显示系统原生桌面图标").as_ptr(),
                );
                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                AppendMenuW(menu, MF_STRING, CMD_OPEN_DESKTOP, to_wide_null("打开桌面文件夹").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_OPEN_DL, to_wide_null("打开下载文件夹 (D:\\Downloads)").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_OPEN_RECYCLE, to_wide_null("打开回收站").as_ptr());
                AppendMenuW(menu, MF_STRING, CMD_OPEN_DATA, to_wide_null("打开配置目录").as_ptr());
                AppendMenuW(menu, MF_STRING | if auto_on { MF_CHECKED } else { 0 }, CMD_AUTOSTART, to_wide_null("开机自启动").as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                AppendMenuW(menu, MF_STRING, CMD_FULL_EXIT, to_wide_null("完全退出程序（并恢复原桌面）").as_ptr());
            }

            let mut pt = POINT::default();
            GetCursorPos(&mut pt);
            SetForegroundWindow(self.host_hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                self.host_hwnd,
                ptr::null(),
            );
            PostMessageW(self.host_hwnd, 0, 0, 0);
            DestroyMenu(menu);

            match cmd as usize {
                CMD_RESUME => self.resume_from_pause(),
                CMD_TOGGLE => self.toggle_all_boxes_visibility(),
                CMD_PAUSE => self.pause_to_native_desktop(),
                CMD_REFRESH => self.refresh_desktop(),
                CMD_NEW_BOX => self.create_new_box(),
                CMD_ALL_ICONS => self.set_all_view_modes(ViewMode::Icons),
                CMD_ALL_LIST => self.set_all_view_modes(ViewMode::List),
                CMD_AUTO_SORT => {
                    self.config.assigns.clear();
                    save_config(&self.config);
                    self.repartition_items();
                }
                CMD_RESET_LAYOUT => self.reset_default_layout(),
                CMD_TOGGLE_SYS_ICONS => {
                    let cur = are_desktop_icons_visible().unwrap_or(false);
                    let _ = set_desktop_icons_visible(!cur);
                }
                CMD_OPEN_DESKTOP => {
                    if let Some(d) = user_desktop_dir() {
                        open_shell_target(&d);
                    } else if let Some(d) = public_desktop_dir() {
                        open_shell_target(&d);
                    }
                }
                CMD_OPEN_DL => open_shell_target(&downloads_dir()),
                CMD_OPEN_RECYCLE => open_shell_target("shell:RecycleBinFolder"),
                CMD_OPEN_DATA => open_shell_target(&crate::config::data_dir_path()),
                CMD_AUTOSTART => {
                    let _ = set_autostart(!auto_on);
                }
                CMD_FULL_EXIT => self.request_restore_and_exit(),
                _ => {}
            }
        }
    }

    pub fn handle_explorer_restarted(&mut self) {
        let dh = find_desktop_windows();
        self.progman = dh.progman;
        for bw in &self.boxes {
            unsafe {
                SetWindowLongPtrW(bw.hwnd, GWLP_HWNDPARENT, self.progman as isize);
            }
        }
        self.apply_all_box_rects(true);
        if !self.config.paused {
            let _ = set_desktop_icons_visible(false);
        }
        self.tray.re_add();
        self.tray.set_paused(self.config.paused);
    }

    pub fn handle_display_change(&mut self) {
        self.relayout_all_boxes(false);
    }

    pub fn request_restore_and_exit(&mut self) {
        save_config(&self.config);
        if let Some(w) = self.watcher.take() {
            w.stop();
        }
        self.tray.remove();
        restore_native_desktop(self.config.orig_icons_visible);
        unsafe {
            UnregisterHotKey(self.host_hwnd, HOTKEY_TOGGLE);
            PostQuitMessage(0);
        }
    }

    pub fn shutdown_cleanup(&mut self) {
        if let Some(w) = self.watcher.take() {
            w.stop();
        }
        unsafe {
            KillTimer(self.host_hwnd, TIMER_ANIM);
            UnregisterHotKey(self.host_hwnd, HOTKEY_TOGGLE);
        }
        self.tray.remove();
        for mut bw in self.boxes.drain(..) {
            bw.destroy_rename_edit();
            unsafe { DestroyWindow(bw.hwnd) };
        }
        if !self.ghost_hwnd.is_null() {
            unsafe { DestroyWindow(self.ghost_hwnd) };
            self.ghost_hwnd = ptr::null_mut();
        }
        if !self.host_hwnd.is_null() {
            unsafe { DestroyWindow(self.host_hwnd) };
            self.host_hwnd = ptr::null_mut();
        }
        restore_native_desktop(self.config.orig_icons_visible);
    }
}

fn open_shell_target(target: &str) {
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            to_wide_null("open").as_ptr(),
            to_wide_null(target).as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

unsafe fn register_host_class(hinstance: HINSTANCE) {
    let cls = to_wide_null(HOST_CLASS_NAME);
    let wc = WNDCLASSEXW {
        cbSize: core::mem::size_of::<WNDCLASSEXW>() as UINT,
        style: 0,
        lpfnWndProc: Some(host_wnd_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: ptr::null_mut(),
        hCursor: ptr::null_mut(),
        hbrBackground: ptr::null_mut(),
        lpszMenuName: ptr::null(),
        lpszClassName: cls.as_ptr(),
        hIconSm: ptr::null_mut(),
    };
    RegisterClassExW(&wc);
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_APP_TRAY => {
            let ev = (lparam & 0xFFFF) as UINT;
            if ev == WM_LBUTTONUP {
                with_app(|app| app.toggle_all_boxes_visibility());
            } else if ev == WM_RBUTTONUP {
                with_app(|app| app.show_tray_menu());
            }
            0
        }
        WM_APP_REFRESH_DESKTOP => {
            with_app(|app| {
                if !app.config.paused {
                    app.refresh_desktop();
                }
            });
            0
        }
        WM_APP_SHOW_ALL => {
            with_app(|app| app.show_all_boxes());
            0
        }
        WM_TIMER => {
            if wparam == TIMER_ANIM {
                with_app(|app| app.tick_animations());
            }
            0
        }
        WM_HOTKEY => {
            if wparam == HOTKEY_TOGGLE as usize {
                with_app(|app| app.toggle_all_boxes_visibility());
            }
            0
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            with_app(|app| app.handle_display_change());
            0
        }
        WM_QUERYENDSESSION => TRUE as LRESULT,
        WM_ENDSESSION => {
            if wparam != 0 {
                with_app(|app| app.request_restore_and_exit());
            }
            0
        }
        WM_CLOSE => {
            with_app(|app| app.request_restore_and_exit());
            0
        }
        _ => {
            let mut handled = false;
            with_app(|app| {
                if msg != 0 && msg == app.taskbar_created_msg {
                    app.handle_explorer_restarted();
                    handled = true;
                } else if msg != 0 && msg == app.restore_msg {
                    app.request_restore_and_exit();
                    handled = true;
                }
            });
            if handled { 0 } else { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
    }
}
