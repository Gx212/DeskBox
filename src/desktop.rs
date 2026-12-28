//! Windows desktop shell integration:
//! - Win10 & Win11 24H2/25H2 (Build 26200) Progman / WorkerW / SHELLDLL_DefView discovery
//! - Idempotent native desktop icon hide/restore (guaranteed escape hatch)
//! - Desktop file enumeration (user + public, deduplicated) & smart categorization
//! - Zero-polling ReadDirectoryChangesW background watcher with burst debouncing

use alloc::string::String;
use alloc::vec::Vec;
use core::sync::atomic::{AtomicBool, Ordering};

use crate::config::{get_env_var, read_reg_string, set_explorer_hide_icons_reg, BoxCategory, SortMode};
use crate::ffi::*;
use crate::rt::*;

pub const WM_APP_REFRESH_DESKTOP: UINT = WM_APP + 10;

pub struct DesktopHandles {
    pub progman: HWND,
    pub def_view: HWND,
    pub list_view: HWND,
}

pub const DOWNLOADS_PATH_PREFERRED: &str = "D:\\Downloads";
const ONE_DAY_FILETIME_TICKS: u64 = 24 * 3600 * 10_000_000;

#[allow(dead_code)]
#[derive(Clone)]
pub struct DesktopItem {
    pub file_name: String,
    pub file_name_lower: String,
    pub display_name: String,
    pub display_u16: Vec<u16>,
    pub meta_u16: Vec<u16>,
    pub full_path: String,
    pub ext_lower: String,
    pub is_dir: bool,
    pub is_download: bool,
    pub is_public: bool,
    pub modified: u64,
    pub size: u64,
    pub default_cat: BoxCategory,
    pub sys_icon_index: i32,
}

/// Robustly locate `Progman`, `SHELLDLL_DefView`, and `SysListView32` across
/// Windows 10, Windows 11 <=23H2, and Windows 11 24H2/25H2 (`Build 26100+`/`26200`).
pub fn find_desktop_windows() -> DesktopHandles {
    unsafe {
        let progman_cls = to_wide_null("Progman");
        let defview_cls = to_wide_null("SHELLDLL_DefView");
        let listview_cls = to_wide_null("SysListView32");

        let progman = FindWindowW(progman_cls.as_ptr(), core::ptr::null());
        let mut def_view: HWND = core::ptr::null_mut();

        // Win11 24H2/25H2 & default Win10: SHELLDLL_DefView is directly under Progman.
        if !progman.is_null() {
            def_view = FindWindowExW(
                progman,
                core::ptr::null_mut(),
                defview_cls.as_ptr(),
                core::ptr::null(),
            );
        }

        // Win10 / Win11 <=23H2 after WorkerW split: search top-level WorkerW windows.
        if def_view.is_null() {
            let mut found: HWND = core::ptr::null_mut();
            EnumWindows(enum_find_defview, (&mut found as *mut HWND) as LPARAM);
            def_view = found;
        }

        let list_view = if !def_view.is_null() {
            FindWindowExW(
                def_view,
                core::ptr::null_mut(),
                listview_cls.as_ptr(),
                core::ptr::null(),
            )
        } else {
            core::ptr::null_mut()
        };

        DesktopHandles { progman, def_view, list_view }
    }
}

unsafe extern "system" fn enum_find_defview(hwnd: HWND, lparam: LPARAM) -> BOOL {
    let defview_cls = to_wide_null("SHELLDLL_DefView");
    let child = FindWindowExW(
        hwnd,
        core::ptr::null_mut(),
        defview_cls.as_ptr(),
        core::ptr::null(),
    );
    if !child.is_null() {
        let out = lparam as *mut HWND;
        *out = child;
        return FALSE; // stop enumerating
    }
    TRUE
}

pub fn are_desktop_icons_visible() -> Option<bool> {
    let h = find_desktop_windows();
    if h.list_view.is_null() {
        None
    } else {
        Some(unsafe { IsWindowVisible(h.list_view) != 0 })
    }
}

/// Idempotently hide or show the native Windows desktop icons using Explorer's
/// official `WM_COMMAND 0x7402` toggle (verified before and after so it never inverts).
pub fn set_desktop_icons_visible(visible: bool) -> bool {
    let h = find_desktop_windows();
    if h.def_view.is_null() || h.list_view.is_null() {
        set_explorer_hide_icons_reg(!visible);
        return false;
    }
    unsafe {
        let cur = IsWindowVisible(h.list_view) != 0;
        if cur == visible {
            return true;
        }
        // Use Explorer's official command so right-click -> View -> Show desktop icons stays synced.
        SendMessageW(h.def_view, WM_COMMAND, WM_COMMAND_TOGGLE_ICONS, 0);
        let after = IsWindowVisible(h.list_view) != 0;
        if after == visible {
            return true;
        }
        // Fallback: force window visibility & registry flag.
        ShowWindow(h.list_view, if visible { SW_SHOW } else { SW_HIDE });
        set_explorer_hide_icons_reg(!visible);
        (IsWindowVisible(h.list_view) != 0) == visible
    }
}

static RESTORED_FLAG: AtomicBool = AtomicBool::new(false);

pub fn mark_active_icons_hidden() {
    RESTORED_FLAG.store(false, Ordering::SeqCst);
}

/// Guaranteed escape hatch: restore native desktop icons (safe to call multiple times).
pub fn restore_native_desktop(restore_to_visible: bool) {
    if RESTORED_FLAG.swap(true, Ordering::SeqCst) {
        return;
    }
    if restore_to_visible {
        let _ = set_desktop_icons_visible(true);
        set_explorer_hide_icons_reg(false);
    }
}

pub fn force_restore_desktop_icons() {
    let _ = set_desktop_icons_visible(true);
    set_explorer_hide_icons_reg(false);
    // Notify Explorer shell of setting change.
    unsafe {
        let param = to_wide_null("TraySettings");
        let mut res: usize = 0;
        SendMessageTimeoutW(
            0xFFFFusize as HWND, // HWND_BROADCAST
            WM_SETTINGCHANGE,
            0,
            param.as_ptr() as LPARAM,
            0x0002, // SMTO_ABORTIFHUNG
            500,
            &mut res,
        );
    }
}

// ---------------------------------------------------------------------------
// Desktop directories & enumeration
// ---------------------------------------------------------------------------

pub fn user_desktop_dir() -> Option<String> {
    if let Some(raw) = read_reg_string(
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders",
        "Desktop",
    ) {
        let expanded = expand_userprofile(&raw);
        if !expanded.is_empty() {
            return Some(trim_trailing_slash(expanded));
        }
    }
    unsafe {
        get_env_var("USERPROFILE").map(|mut p| {
            if !p.ends_with('\\') {
                p.push('\\');
            }
            p.push_str("Desktop");
            p
        })
    }
}

pub fn public_desktop_dir() -> Option<String> {
    unsafe {
        get_env_var("PUBLIC").map(|mut p| {
            if !p.ends_with('\\') {
                p.push('\\');
            }
            p.push_str("Desktop");
            p
        })
    }
}

pub fn downloads_dir() -> String {
    unsafe {
        let wp = to_wide_null(DOWNLOADS_PATH_PREFERRED);
        let attrs = GetFileAttributesW(wp.as_ptr());
        if attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0 {
            return String::from(DOWNLOADS_PATH_PREFERRED);
        }
        if let Some(mut up) = get_env_var("USERPROFILE") {
            if !up.ends_with('\\') {
                up.push('\\');
            }
            up.push_str("Downloads");
            return up;
        }
        String::from(DOWNLOADS_PATH_PREFERRED)
    }
}

fn current_filetime() -> u64 {
    unsafe {
        let mut ft = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        GetSystemTimeAsFileTime(&mut ft);
        ft.to_u64()
    }
}

fn item_meta_text(is_dir: bool, is_download: bool, ext: &str, now_ft: u64, ts: u64) -> String {
    if is_download {
        return format_relative_age(now_ft, ts);
    }
    if is_dir {
        return String::from("文件夹");
    }
    if !ext.is_empty() && ext.len() <= 6 {
        let mut s = String::with_capacity(ext.len());
        for c in ext.chars() {
            s.push(c.to_ascii_uppercase());
        }
        return s;
    }
    String::new()
}

fn expand_userprofile(s: &str) -> String {
    let lower = ascii_lower_string(s);
    if let Some(pos) = lower.find("%userprofile%") {
        if let Some(up) = unsafe { get_env_var("USERPROFILE") } {
            let mut out = String::with_capacity(s.len() + up.len());
            out.push_str(&s[..pos]);
            out.push_str(&up);
            out.push_str(&s[pos + "%userprofile%".len()..]);
            return out;
        }
    }
    String::from(s)
}

fn trim_trailing_slash(mut s: String) -> String {
    while s.len() > 3 && (s.ends_with('\\') || s.ends_with('/')) {
        s.pop();
    }
    s
}

/// Enumerate User Desktop, Public Desktop, and recent (<=24h) items in D:\Downloads.
/// Never touches or modifies any file on disk.
pub fn scan_desktop_items() -> Vec<DesktopItem> {
    let now_ft = current_filetime();
    let mut items = Vec::with_capacity(64);
    if let Some(dir) = user_desktop_dir() {
        scan_one_dir(&dir, false, false, now_ft, None, &mut items);
    }
    if let Some(pub_dir) = public_desktop_dir() {
        scan_one_dir(&pub_dir, true, false, now_ft, None, &mut items);
    }
    let dl_dir = downloads_dir();
    let cutoff = now_ft.saturating_sub(ONE_DAY_FILETIME_TICKS);
    scan_one_dir(&dl_dir, false, true, now_ft, Some(cutoff), &mut items);
    items
}

fn scan_one_dir(
    dir: &str,
    is_public: bool,
    is_download: bool,
    now_ft: u64,
    min_recent_ft: Option<u64>,
    out: &mut Vec<DesktopItem>,
) {
    unsafe {
        let mut pattern = String::from(dir);
        if !pattern.ends_with('\\') {
            pattern.push('\\');
        }
        pattern.push('*');
        let wp = to_wide_null(&pattern);

        let mut fd: WIN32_FIND_DATAW = core::mem::zeroed();
        let h = FindFirstFileW(wp.as_ptr(), &mut fd);
        if h == INVALID_HANDLE_VALUE {
            return;
        }

        loop {
            let name = from_wide_slice(&fd.cFileName);
            let attrs = fd.dwFileAttributes;
            let skip = name.is_empty()
                || name == "."
                || name == ".."
                || (attrs & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM)) != 0
                || eq_ignore_ascii_case(&name, "desktop.ini")
                || eq_ignore_ascii_case(&name, "thumbs.db");

            if !skip {
                let ts = fd.ftLastWriteTime.to_u64().max(fd.ftCreationTime.to_u64());
                let recent_ok = match min_recent_ft {
                    Some(cutoff) => ts >= cutoff,
                    None => true,
                };
                if recent_ok {
                    let lower = ascii_lower_string(&name);
                    let dup = !is_download
                        && out
                            .iter()
                            .any(|existing| !existing.is_download && existing.file_name_lower == lower);
                    if !dup {
                        let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
                        let mut full = String::from(dir);
                        if !full.ends_with('\\') {
                            full.push('\\');
                        }
                        full.push_str(&name);
                        let ext = extension_lower(&name, is_dir);
                        let disp = display_name_for_item(&name, is_dir);
                        let disp_u16 = to_wide(&disp);
                        let meta_str = item_meta_text(is_dir, is_download, &ext, now_ft, ts);
                        let meta_u16 = to_wide(&meta_str);
                        let default_cat = if is_download {
                            BoxCategory::Downloads
                        } else {
                            classify_item(is_dir, &ext)
                        };
                        let size = ((fd.nFileSizeHigh as u64) << 32) | (fd.nFileSizeLow as u64);

                        out.push(DesktopItem {
                            file_name: name,
                            file_name_lower: lower,
                            display_name: disp,
                            display_u16: disp_u16,
                            meta_u16,
                            full_path: full,
                            ext_lower: ext,
                            is_dir,
                            is_download,
                            is_public,
                            modified: ts,
                            size,
                            default_cat,
                            sys_icon_index: -1,
                        });
                    }
                }
            }

            if FindNextFileW(h, &mut fd) == 0 {
                break;
            }
        }
        FindClose(h);
    }
}

pub fn classify_item(is_dir: bool, ext: &str) -> BoxCategory {
    if is_dir {
        return BoxCategory::Folders;
    }
    match ext {
        // 常用软件 / 快捷方式
        "lnk" | "url" | "appref-ms" | "desklink" => BoxCategory::Apps,

        // 文档资料 / 表格 / 演示 / 笔记 / 代码
        "doc" | "docx" | "pdf" | "txt" | "md" | "markdown" | "rtf" | "odt" | "wps"
        | "xls" | "xlsx" | "xlsm" | "csv" | "et" | "tsv"
        | "ppt" | "pptx" | "dps" | "odp"
        | "epub" | "mobi" | "azw3" | "xmind" | "drawio" | "one"
        | "json" | "xml" | "yaml" | "yml" | "toml" | "ini" | "cfg" | "log" | "sql"
        | "py" | "rs" | "c" | "cpp" | "h" | "hpp" | "cs" | "java" | "go" | "js" | "ts"
        | "tsx" | "jsx" | "html" | "css" | "scss" | "vue" | "ipynb" => BoxCategory::Docs,

        // 图片与音视频媒体
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "ico" | "tif" | "tiff"
        | "heic" | "heif" | "avif" | "raw" | "cr2" | "nef" | "psd" | "ai" | "eps" | "fig"
        | "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v"
        | "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "wma" | "opus" => BoxCategory::Media,

        // 压缩包、安装包、脚本与其他 → 临时收纳
        _ => BoxCategory::Temp,
    }
}

pub fn sort_item_indices(items: &[DesktopItem], indices: &mut [usize], mode: SortMode) {
    indices.sort_by(|&ai, &bi| {
        let a = &items[ai];
        let b = &items[bi];
        match mode {
            SortMode::Name => match (a.is_dir, b.is_dir) {
                (true, false) => core::cmp::Ordering::Less,
                (false, true) => core::cmp::Ordering::Greater,
                _ => cmp_natural(&a.display_name, &b.display_name),
            },
            SortMode::Modified => b
                .modified
                .cmp(&a.modified)
                .then_with(|| cmp_natural(&a.display_name, &b.display_name)),
            SortMode::Kind => match (a.is_dir, b.is_dir) {
                (true, false) => core::cmp::Ordering::Less,
                (false, true) => core::cmp::Ordering::Greater,
                _ => a
                    .ext_lower
                    .cmp(&b.ext_lower)
                    .then_with(|| cmp_natural(&a.display_name, &b.display_name)),
            },
        }
    });
}

// ---------------------------------------------------------------------------
// Zero-polling ReadDirectoryChangesW background watcher thread
// ---------------------------------------------------------------------------

struct WatcherCtx {
    notify_hwnd: HWND,
    stop_event: HANDLE,
    dirs: Vec<String>,
}

pub struct DesktopWatcher {
    stop_event: HANDLE,
    thread: HANDLE,
}

impl DesktopWatcher {
    pub fn start(notify_hwnd: HWND) -> Option<Self> {
        unsafe {
            let stop_event = CreateEventW(core::ptr::null_mut(), TRUE, FALSE, core::ptr::null());
            if stop_event.is_null() {
                return None;
            }
            let mut dirs = Vec::with_capacity(3);
            if let Some(d) = user_desktop_dir() {
                dirs.push(d);
            }
            if let Some(d) = public_desktop_dir() {
                dirs.push(d);
            }
            let dl = downloads_dir();
            if !dirs.iter().any(|d| d.eq_ignore_ascii_case(&dl)) {
                dirs.push(dl);
            }
            if dirs.is_empty() {
                CloseHandle(stop_event);
                return None;
            }
            let ctx = alloc::boxed::Box::into_raw(alloc::boxed::Box::new(WatcherCtx {
                notify_hwnd,
                stop_event,
                dirs,
            }));
            let mut tid = 0u32;
            // Tiny 64 KB stack saves committed RAM vs default 1 MB thread stack.
            let thread = CreateThread(
                core::ptr::null_mut(),
                64 * 1024,
                watcher_thread_proc,
                ctx.cast(),
                0,
                &mut tid,
            );
            if thread.is_null() {
                drop(alloc::boxed::Box::from_raw(ctx));
                CloseHandle(stop_event);
                return None;
            }
            Some(Self { stop_event, thread })
        }
    }

    pub fn stop(mut self) {
        unsafe {
            if !self.stop_event.is_null() {
                SetEvent(self.stop_event);
            }
            if !self.thread.is_null() {
                WaitForSingleObject(self.thread, 1500);
                CloseHandle(self.thread);
                self.thread = core::ptr::null_mut();
            }
            if !self.stop_event.is_null() {
                CloseHandle(self.stop_event);
                self.stop_event = core::ptr::null_mut();
            }
        }
    }
}

impl Drop for DesktopWatcher {
    fn drop(&mut self) {
        unsafe {
            if !self.stop_event.is_null() {
                SetEvent(self.stop_event);
            }
            if !self.thread.is_null() {
                WaitForSingleObject(self.thread, 1000);
                CloseHandle(self.thread);
            }
            if !self.stop_event.is_null() {
                CloseHandle(self.stop_event);
            }
        }
    }
}

struct DirWatch {
    dir_handle: HANDLE,
    ov: alloc::boxed::Box<OVERLAPPED>,
    buf: alloc::boxed::Box<[u8; 4096]>,
    pending: bool,
}

unsafe extern "system" fn watcher_thread_proc(param: LPVOID) -> DWORD {
    let ctx = alloc::boxed::Box::from_raw(param as *mut WatcherCtx);
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_SIZE;

    let mut watches: Vec<DirWatch> = Vec::with_capacity(ctx.dirs.len());
    let mut handles: Vec<HANDLE> = Vec::with_capacity(ctx.dirs.len() + 1);
    handles.push(ctx.stop_event);

    for d in &ctx.dirs {
        let wd = to_wide_null(d);
        let h = CreateFileW(
            wd.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            core::ptr::null_mut(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
            core::ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            continue;
        }
        let ev = CreateEventW(core::ptr::null_mut(), TRUE, FALSE, core::ptr::null());
        if ev.is_null() {
            CloseHandle(h);
            continue;
        }
        let mut ov: alloc::boxed::Box<OVERLAPPED> = alloc::boxed::Box::new(core::mem::zeroed());
        ov.hEvent = ev;
        let buf = alloc::boxed::Box::new([0u8; 4096]);
        let mut dw = DirWatch { dir_handle: h, ov, buf, pending: false };
        arm_watch(&mut dw, filter);
        handles.push(ev);
        watches.push(dw);
    }

    if watches.is_empty() {
        return 0;
    }

    let mut dirty = false;
    loop {
        // Infinite wait when clean (0.0% CPU!), 180ms debounce timeout when coalescing file bursts.
        let timeout = if dirty { 180 } else { 0xFFFF_FFFF };
        let res = WaitForMultipleObjects(handles.len() as DWORD, handles.as_ptr(), FALSE, timeout);

        if res == WAIT_OBJECT_0 {
            break; // stop requested
        } else if res == WAIT_TIMEOUT {
            if dirty {
                dirty = false;
                PostMessageW(ctx.notify_hwnd, WM_APP_REFRESH_DESKTOP, 0, 0);
            }
        } else if res > WAIT_OBJECT_0 && (res as usize) < handles.len() {
            let idx = (res - WAIT_OBJECT_0 - 1) as usize;
            let dw = &mut watches[idx];
            let mut bytes = 0u32;
            let _ = GetOverlappedResult(dw.dir_handle, &*dw.ov, &mut bytes, FALSE);
            dw.pending = false;
            ResetEvent(dw.ov.hEvent);
            arm_watch(dw, filter);
            dirty = true;
        } else {
            break;
        }
    }

    for dw in &mut watches {
        if dw.pending {
            CancelIo(dw.dir_handle);
            let mut bytes = 0u32;
            let _ = GetOverlappedResult(dw.dir_handle, &*dw.ov, &mut bytes, TRUE);
        }
        CloseHandle(dw.ov.hEvent);
        CloseHandle(dw.dir_handle);
    }
    0
}

unsafe fn arm_watch(dw: &mut DirWatch, filter: DWORD) {
    let mut bytes = 0u32;
    let ok = ReadDirectoryChangesW(
        dw.dir_handle,
        dw.buf.as_mut_ptr().cast(),
        dw.buf.len() as DWORD,
        FALSE,
        filter,
        &mut bytes,
        &mut *dw.ov,
        core::ptr::null_mut(),
    );
    dw.pending = ok != 0 || GetLastError() == ERROR_IO_PENDING;
}
