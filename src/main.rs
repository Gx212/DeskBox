//! DeskBox — Ultra-lightweight Windows 11 dark frosted-glass desktop organizer boxes.
//! Pure `#![no_std]` + `alloc` Rust, Direct2D + DirectWrite + DWM Acrylic, zero CRT bloat.

#![no_std]
#![no_main]
#![windows_subsystem = "windows"]

extern crate alloc;

mod app;
mod box_win;
mod config;
mod desktop;
mod ffi;
mod gfx;
mod icons;
mod rt;
mod theme;
mod tray;

use core::panic::PanicInfo;
use core::ptr;

use app::{set_global_app, AppState, HOST_CLASS_NAME, RESTORE_MSG_NAME, WM_APP_SHOW_ALL};
use desktop::force_restore_desktop_icons;
use ffi::*;
use rt::{from_wide_ptr, to_wide_null};

const HWND_MESSAGE: HWND = -3isize as HWND;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    // Guaranteed escape hatch: always restore native desktop icons on any fatal panic.
    force_restore_desktop_icons();
    unsafe { ExitProcess(1) }
}

fn find_host_window() -> HWND {
    unsafe {
        let cls = to_wide_null(HOST_CLASS_NAME);
        FindWindowExW(HWND_MESSAGE, ptr::null_mut(), cls.as_ptr(), ptr::null())
    }
}

fn command_line_has_flag(flag: &str) -> bool {
    let cmd = unsafe { from_wide_ptr(GetCommandLineW()) };
    cmd.split_whitespace().any(|tok| tok.eq_ignore_ascii_case(flag))
}

#[no_mangle]
pub unsafe extern "system" fn mainCRTStartup() -> ! {
    // 1. Escape-hatch CLI mode: `DeskBox.exe --restore`
    //    Signals any running instance to exit cleanly and unconditionally restores desktop icons.
    if command_line_has_flag("--restore") || command_line_has_flag("/restore") {
        let host = find_host_window();
        if !host.is_null() {
            let msg = RegisterWindowMessageW(to_wide_null(RESTORE_MSG_NAME).as_ptr());
            if msg != 0 {
                let mut res: usize = 0;
                SendMessageTimeoutW(host, msg, 0, 0, 0x0002, 2000, &mut res);
            }
            Sleep(250);
        }
        force_restore_desktop_icons();
        ExitProcess(0);
    }

    // 2. Single-instance guard: prevent duplicate overlays and duplicate icon hides.
    let mutex_name = to_wide_null("Local\\DeskBox_SingleInstance_v1");
    let mutex = CreateMutexW(ptr::null_mut(), FALSE, mutex_name.as_ptr());
    if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
        let host = find_host_window();
        if !host.is_null() {
            PostMessageW(host, WM_APP_SHOW_ALL, 0, 0);
        }
        CloseHandle(mutex);
        ExitProcess(0);
    }

    // 3. Per-monitor DPI awareness v2 + dark native context menus + COM STA.
    enable_per_monitor_dpi_v2();
    enable_dark_context_menus();
    let _ = CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED);

    let hinstance = GetModuleHandleW(ptr::null());
    let Some(mut app) = AppState::init(hinstance) else {
        force_restore_desktop_icons();
        CoUninitialize();
        if !mutex.is_null() {
            CloseHandle(mutex);
        }
        ExitProcess(1);
    };

    // 4. Zero-idle-CPU Win32 message loop (blocks cleanly in kernel when idle).
    let mut msg: MSG = core::mem::zeroed();
    while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    // 5. Clean teardown & restore original desktop state.
    app.shutdown_cleanup();
    set_global_app(ptr::null_mut());
    drop(app);
    CoUninitialize();
    if !mutex.is_null() {
        CloseHandle(mutex);
    }
    ExitProcess(0);
}
