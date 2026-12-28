//! Atomic UTF-8 configuration (v2 docked zero-overlap layout), view modes,
//! download-box source settings, and autostart registry helpers.

use alloc::string::String;
use alloc::vec::Vec;

use crate::ffi::*;
use crate::rt::*;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BoxCategory {
    Apps = 0,
    Docs = 1,
    Media = 2,
    Folders = 3,
    Temp = 4,
    Custom = 5,
    Downloads = 6,
}

impl BoxCategory {
    pub fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Apps,
            1 => Self::Docs,
            2 => Self::Media,
            3 => Self::Folders,
            4 => Self::Temp,
            6 => Self::Downloads,
            _ => Self::Custom,
        }
    }

    pub fn dot_color(self) -> crate::theme::Rgba {
        match self {
            Self::Apps => crate::theme::DOT_APPS,
            Self::Docs => crate::theme::DOT_DOCS,
            Self::Media => crate::theme::DOT_MEDIA,
            Self::Folders => crate::theme::DOT_FOLDERS,
            Self::Temp => crate::theme::DOT_TEMP,
            Self::Downloads => crate::theme::DOT_DOWNLOADS,
            Self::Custom => crate::theme::DOT_CUSTOM,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum SortMode {
    Name = 0,
    Modified = 1,
    Kind = 2,
}

impl SortMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Modified,
            2 => Self::Kind,
            _ => Self::Name,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ViewMode {
    Icons = 0,
    List = 1,
}

impl ViewMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::List,
            _ => Self::Icons,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum BoxSource {
    Desktop = 0,
    Downloads = 1,
}

impl BoxSource {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Downloads,
            _ => Self::Desktop,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum DockColumn {
    Left = 0,
    Right = 1,
}

impl DockColumn {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Right,
            _ => Self::Left,
        }
    }
}

#[derive(Clone)]
pub struct BoxConfig {
    pub id: u32,
    pub title: String,
    pub category: BoxCategory,
    pub column: DockColumn,
    pub order: u32,
    pub collapsed: bool,
    pub sort: SortMode,
    pub view: ViewMode,
    pub source: BoxSource,
}

#[derive(Clone)]
pub struct ManualAssign {
    pub file_lower: String,
    pub box_id: u32,
}

#[derive(Clone)]
pub struct AppConfig {
    pub orig_icons_visible: bool,
    pub has_saved_orig: bool,
    pub boxes_hidden: bool,
    pub paused: bool,
    pub next_box_id: u32,
    pub boxes: Vec<BoxConfig>,
    pub assigns: Vec<ManualAssign>,
}

impl AppConfig {
    pub fn default_v2() -> Self {
        Self {
            orig_icons_visible: true,
            has_saved_orig: false,
            boxes_hidden: false,
            paused: false,
            next_box_id: 7,
            boxes: default_boxes(),
            assigns: Vec::new(),
        }
    }

    pub fn get_assign(&self, file_lower: &str) -> Option<u32> {
        self.assigns
            .iter()
            .find(|a| a.file_lower == file_lower)
            .map(|a| a.box_id)
    }

    pub fn set_assign(&mut self, file_lower: &str, box_id: u32) {
        if let Some(a) = self.assigns.iter_mut().find(|a| a.file_lower == file_lower) {
            a.box_id = box_id;
        } else {
            self.assigns.push(ManualAssign {
                file_lower: String::from(file_lower),
                box_id,
            });
        }
    }

    pub fn remove_assigns_for_box(&mut self, box_id: u32) {
        self.assigns.retain(|a| a.box_id != box_id);
    }

    pub fn find_desktop_box_for_category(&self, cat: BoxCategory) -> Option<u32> {
        if let Some(b) = self
            .boxes
            .iter()
            .find(|b| b.source == BoxSource::Desktop && b.category == cat)
        {
            return Some(b.id);
        }
        if let Some(b) = self
            .boxes
            .iter()
            .find(|b| b.source == BoxSource::Desktop && b.category == BoxCategory::Temp)
        {
            return Some(b.id);
        }
        self.boxes
            .iter()
            .find(|b| b.source == BoxSource::Desktop)
            .map(|b| b.id)
    }
}

/// Curated 6-box docked layout (impossible to overlap, leaves center wallpaper wide open):
/// - Left column:  常用软件 (auto-widened to fit all apps with zero scrolling!)
/// - Right column: 最近下载 (D:\Downloads 最近24小时，默认列表视图) -> 文件夹 -> 文档资料 -> 图片媒体 -> 临时收纳
pub fn default_boxes() -> Vec<BoxConfig> {
    let mut boxes = Vec::with_capacity(6);
    boxes.push(BoxConfig {
        id: 1,
        title: String::from("常用软件"),
        category: BoxCategory::Apps,
        column: DockColumn::Left,
        order: 0,
        collapsed: false,
        sort: SortMode::Name,
        view: ViewMode::Icons,
        source: BoxSource::Desktop,
    });
    boxes.push(BoxConfig {
        id: 6,
        title: String::from("最近下载"),
        category: BoxCategory::Downloads,
        column: DockColumn::Right,
        order: 0,
        collapsed: false,
        sort: SortMode::Modified,
        view: ViewMode::List,
        source: BoxSource::Downloads,
    });
    boxes.push(BoxConfig {
        id: 4,
        title: String::from("文件夹"),
        category: BoxCategory::Folders,
        column: DockColumn::Right,
        order: 1,
        collapsed: false,
        sort: SortMode::Name,
        view: ViewMode::Icons,
        source: BoxSource::Desktop,
    });
    boxes.push(BoxConfig {
        id: 2,
        title: String::from("文档资料"),
        category: BoxCategory::Docs,
        column: DockColumn::Right,
        order: 2,
        collapsed: false,
        sort: SortMode::Name,
        view: ViewMode::List,
        source: BoxSource::Desktop,
    });
    boxes.push(BoxConfig {
        id: 3,
        title: String::from("图片媒体"),
        category: BoxCategory::Media,
        column: DockColumn::Right,
        order: 3,
        collapsed: false,
        sort: SortMode::Name,
        view: ViewMode::Icons,
        source: BoxSource::Desktop,
    });
    boxes.push(BoxConfig {
        id: 5,
        title: String::from("临时收纳"),
        category: BoxCategory::Temp,
        column: DockColumn::Right,
        order: 4,
        collapsed: false,
        sort: SortMode::Name,
        view: ViewMode::Icons,
        source: BoxSource::Desktop,
    });
    boxes
}

pub fn data_dir_path() -> String {
    unsafe {
        if let Some(local) = get_env_var("LOCALAPPDATA") {
            let mut p = local;
            if !p.ends_with('\\') {
                p.push('\\');
            }
            p.push_str("DeskBox");
            return p;
        }
        let mut dir = exe_dir();
        if !dir.ends_with('\\') {
            dir.push('\\');
        }
        dir.push_str("DeskBoxData");
        dir
    }
}

pub fn config_file_path() -> String {
    let mut p = data_dir_path();
    p.push_str("\\config.txt");
    p
}

pub fn ensure_data_dir() {
    let dir = data_dir_path();
    let w = to_wide_null(&dir);
    unsafe {
        let _ = CreateDirectoryW(w.as_ptr(), core::ptr::null_mut());
    }
}

pub unsafe fn get_env_var(name: &str) -> Option<String> {
    let wn = to_wide_null(name);
    let mut buf = [0u16; 512];
    let n = GetEnvironmentVariableW(wn.as_ptr(), buf.as_mut_ptr(), buf.len() as DWORD);
    if n == 0 || n >= buf.len() as DWORD {
        None
    } else {
        Some(String::from_utf16_lossy(&buf[..n as usize]))
    }
}

pub unsafe fn exe_path() -> String {
    let mut buf = [0u16; 1024];
    let n = GetModuleFileNameW(core::ptr::null_mut(), buf.as_mut_ptr(), buf.len() as DWORD);
    if n == 0 {
        String::new()
    } else {
        String::from_utf16_lossy(&buf[..n as usize])
    }
}

pub unsafe fn exe_dir() -> String {
    let p = exe_path();
    match p.rfind('\\') {
        Some(i) => String::from(&p[..i]),
        None => String::from("."),
    }
}

pub fn load_config() -> AppConfig {
    let path = config_file_path();
    let bytes = match read_file_bytes(&path) {
        Some(b) => b,
        None => return AppConfig::default_v2(),
    };
    let text = match core::str::from_utf8(&bytes) {
        Ok(t) => t,
        Err(_) => return AppConfig::default_v2(),
    };

    let mut version = 1u32;
    let mut cfg = AppConfig {
        orig_icons_visible: true,
        has_saved_orig: false,
        boxes_hidden: false,
        paused: false,
        next_box_id: 7,
        boxes: Vec::new(),
        assigns: Vec::new(),
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let eq = match line.find('=') {
            Some(i) => i,
            None => continue,
        };
        let key = &line[..eq];
        let val = &line[eq + 1..];
        match key {
            "version" => {
                if let Some(v) = parse_u64(val) {
                    version = v as u32;
                }
            }
            "orig_icons_visible" => {
                cfg.orig_icons_visible = val != "0";
                cfg.has_saved_orig = true;
            }
            "boxes_hidden" => {
                cfg.boxes_hidden = val == "1";
            }
            "next_box_id" => {
                if let Some(n) = parse_u64(val) {
                    cfg.next_box_id = (n as u32).max(1);
                }
            }
            "box2" => {
                let parts: Vec<&str> = val.split('|').collect();
                if parts.len() >= 9 {
                    if let (Some(id), Some(cat), Some(col), Some(ord), Some(sort), Some(view), Some(src)) = (
                        parse_u64(parts[0]),
                        parse_u64(parts[2]),
                        parse_u64(parts[3]),
                        parse_u64(parts[4]),
                        parse_u64(parts[6]),
                        parse_u64(parts[7]),
                        parse_u64(parts[8]),
                    ) {
                        let b = BoxConfig {
                            id: id as u32,
                            title: config_unescape(parts[1]),
                            category: BoxCategory::from_u8(cat as u8),
                            column: DockColumn::from_u8(col as u8),
                            order: ord as u32,
                            collapsed: parts[5] == "1",
                            sort: SortMode::from_u8(sort as u8),
                            view: ViewMode::from_u8(view as u8),
                            source: BoxSource::from_u8(src as u8),
                        };
                        if b.id >= cfg.next_box_id {
                            cfg.next_box_id = b.id + 1;
                        }
                        cfg.boxes.push(b);
                    }
                }
            }
            "assign" => {
                let parts: Vec<&str> = val.split('|').collect();
                if parts.len() == 2 {
                    if let Some(bid) = parse_u64(parts[1]) {
                        cfg.assigns.push(ManualAssign {
                            file_lower: config_unescape(parts[0]),
                            box_id: bid as u32,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    // Migrate v1 overlapping free-positioned configs cleanly into v2 docked layout
    // while preserving original icon visibility state & manual file assignments.
    if version < 2 || cfg.boxes.is_empty() {
        cfg.boxes = default_boxes();
        cfg.next_box_id = 7;
        cfg.boxes_hidden = false;
    } else if !cfg.boxes.iter().any(|b| b.source == BoxSource::Downloads) {
        let id = cfg.next_box_id;
        cfg.next_box_id += 1;
        for b in cfg.boxes.iter_mut().filter(|b| b.column == DockColumn::Right) {
            b.order = b.order.saturating_add(1);
        }
        cfg.boxes.push(BoxConfig {
            id,
            title: String::from("最近下载"),
            category: BoxCategory::Downloads,
            column: DockColumn::Right,
            order: 0,
            collapsed: false,
            sort: SortMode::Modified,
            view: ViewMode::List,
            source: BoxSource::Downloads,
        });
    }
    cfg
}

pub fn save_config(cfg: &AppConfig) {
    ensure_data_dir();
    let mut out = String::with_capacity(2048);
    out.push_str("# DeskBox v2 docked layout & escape-hatch state (auto-generated, UTF-8)\n");
    out.push_str("version=2\n");
    out.push_str("orig_icons_visible=");
    out.push(if cfg.orig_icons_visible { '1' } else { '0' });
    out.push('\n');
    out.push_str("boxes_hidden=");
    out.push(if cfg.boxes_hidden { '1' } else { '0' });
    out.push('\n');
    out.push_str("next_box_id=");
    push_u64(&mut out, cfg.next_box_id as u64);
    out.push('\n');

    for b in &cfg.boxes {
        out.push_str("box2=");
        push_u64(&mut out, b.id as u64);
        out.push('|');
        out.push_str(&config_escape(&b.title));
        out.push('|');
        push_u64(&mut out, b.category as u64);
        out.push('|');
        push_u64(&mut out, b.column as u64);
        out.push('|');
        push_u64(&mut out, b.order as u64);
        out.push('|');
        out.push(if b.collapsed { '1' } else { '0' });
        out.push('|');
        push_u64(&mut out, b.sort as u64);
        out.push('|');
        push_u64(&mut out, b.view as u64);
        out.push('|');
        push_u64(&mut out, b.source as u64);
        out.push('\n');
    }

    for a in &cfg.assigns {
        out.push_str("assign=");
        out.push_str(&config_escape(&a.file_lower));
        out.push('|');
        push_u64(&mut out, a.box_id as u64);
        out.push('\n');
    }

    let path = config_file_path();
    let mut tmp = path.clone();
    tmp.push_str(".tmp");
    if write_file_bytes(&tmp, out.as_bytes()) {
        let w_tmp = to_wide_null(&tmp);
        let w_dst = to_wide_null(&path);
        unsafe {
            let _ = MoveFileExW(w_tmp.as_ptr(), w_dst.as_ptr(), MOVEFILE_REPLACE_EXISTING);
        }
    }
}

fn read_file_bytes(path: &str) -> Option<Vec<u8>> {
    unsafe {
        let wp = to_wide_null(path);
        let h = CreateFileW(
            wp.as_ptr(),
            GENERIC_READ,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            core::ptr::null_mut(),
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            core::ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut size: i64 = 0;
        if GetFileSizeEx(h, &mut size) == 0 || size < 0 || size > 4 * 1024 * 1024 {
            CloseHandle(h);
            return None;
        }
        let mut buf = alloc::vec![0u8; size as usize];
        let mut read = 0u32;
        let ok = if size == 0 {
            true
        } else {
            ReadFile(
                h,
                buf.as_mut_ptr().cast(),
                size as DWORD,
                &mut read,
                core::ptr::null_mut(),
            ) != 0
        };
        CloseHandle(h);
        if ok {
            buf.truncate(read as usize);
            Some(buf)
        } else {
            None
        }
    }
}

fn write_file_bytes(path: &str, data: &[u8]) -> bool {
    unsafe {
        let wp = to_wide_null(path);
        let h = CreateFileW(
            wp.as_ptr(),
            GENERIC_WRITE,
            0,
            core::ptr::null_mut(),
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            core::ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut written = 0u32;
        let ok = WriteFile(
            h,
            data.as_ptr().cast(),
            data.len() as DWORD,
            &mut written,
            core::ptr::null_mut(),
        ) != 0
            && written == data.len() as DWORD;
        CloseHandle(h);
        ok
    }
}

// ---------------------------------------------------------------------------
// Autostart & Explorer HideIcons registry helpers
// ---------------------------------------------------------------------------

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const ADVANCED_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
const RUN_VALUE: &str = "DeskBox";

pub fn is_autostart_enabled() -> bool {
    unsafe {
        let k = to_wide_null(RUN_KEY);
        let v = to_wide_null(RUN_VALUE);
        let mut hkey: HKEY = core::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut typ = 0u32;
        let mut len = 0u32;
        let exists = RegQueryValueExW(
            hkey,
            v.as_ptr(),
            core::ptr::null_mut(),
            &mut typ,
            core::ptr::null_mut(),
            &mut len,
        ) == 0
            && len > 0;
        RegCloseKey(hkey);
        exists
    }
}

pub fn set_autostart(enable: bool) -> bool {
    unsafe {
        let k = to_wide_null(RUN_KEY);
        let v = to_wide_null(RUN_VALUE);
        let mut hkey: HKEY = core::ptr::null_mut();
        let mut disp = 0u32;
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            0,
            core::ptr::null_mut(),
            0,
            KEY_WRITE,
            core::ptr::null_mut(),
            &mut hkey,
            &mut disp,
        ) != 0
        {
            return false;
        }
        let ok = if enable {
            let mut cmd = String::from("\"");
            cmd.push_str(&exe_path());
            cmd.push('"');
            let wc = to_wide_null(&cmd);
            RegSetValueExW(
                hkey,
                v.as_ptr(),
                0,
                REG_SZ,
                wc.as_ptr().cast(),
                (wc.len() * 2) as DWORD,
            ) == 0
        } else {
            let r = RegDeleteValueW(hkey, v.as_ptr());
            r == 0 || r == 2
        };
        RegCloseKey(hkey);
        ok
    }
}

pub fn set_explorer_hide_icons_reg(hide: bool) {
    unsafe {
        let k = to_wide_null(ADVANCED_KEY);
        let v = to_wide_null("HideIcons");
        let mut hkey: HKEY = core::ptr::null_mut();
        let mut disp = 0u32;
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            k.as_ptr(),
            0,
            core::ptr::null_mut(),
            0,
            KEY_WRITE,
            core::ptr::null_mut(),
            &mut hkey,
            &mut disp,
        ) == 0
        {
            let val: DWORD = if hide { 1 } else { 0 };
            let _ = RegSetValueExW(
                hkey,
                v.as_ptr(),
                0,
                REG_DWORD,
                (&val as *const DWORD).cast(),
                4,
            );
            RegCloseKey(hkey);
        }
    }
}

pub fn read_reg_string(subkey: &str, value_name: &str) -> Option<String> {
    unsafe {
        let k = to_wide_null(subkey);
        let v = to_wide_null(value_name);
        let mut hkey: HKEY = core::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, k.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return None;
        }
        let mut typ = 0u32;
        let mut bytes = [0u16; 512];
        let mut len = (bytes.len() * 2) as DWORD;
        let r = RegQueryValueExW(
            hkey,
            v.as_ptr(),
            core::ptr::null_mut(),
            &mut typ,
            bytes.as_mut_ptr().cast(),
            &mut len,
        );
        RegCloseKey(hkey);
        if r == 0 && len >= 2 {
            let u16_len = (len as usize) / 2;
            Some(from_wide_slice(&bytes[..u16_len]))
        } else {
            None
        }
    }
}

pub fn primary_work_area_and_dpi() -> (RECT, u32) {
    unsafe {
        let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: core::mem::size_of::<MONITORINFO>() as DWORD,
            rcMonitor: RECT { left: 0, top: 0, right: 1920, bottom: 1080 },
            rcWork: RECT { left: 0, top: 0, right: 1920, bottom: 1032 },
            dwFlags: 0,
        };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let dpi = get_monitor_dpi(mon);
        (mi.rcWork, dpi)
    }
}
