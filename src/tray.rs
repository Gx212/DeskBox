//! Procedural Win11 frosted-grid tray icon with active / paused visual states.
//! Always stays resident in the taskbar notification area when paused so reopening is 1 click.

use crate::ffi::*;
use crate::rt::to_wide_null;

pub const WM_APP_TRAY: UINT = WM_APP + 1;
const TRAY_ICON_ID: UINT = 1;

pub struct TrayIcon {
    hwnd: HWND,
    icon_active: HICON,
    icon_paused: HICON,
    paused: bool,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let icon_active = unsafe { create_bento_icon(false) };
        let icon_paused = unsafe { create_bento_icon(true) };
        Self { hwnd, icon_active, icon_paused, paused: false, added: false }
    }

    pub fn add(&mut self) {
        if self.added {
            return;
        }
        unsafe {
            let mut nid = self.build_nid(NIF_MESSAGE | NIF_ICON | NIF_TIP);
            if Shell_NotifyIconW(NIM_ADD, &mut nid) != 0 {
                self.added = true;
            }
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if !self.added {
            self.add();
            return;
        }
        unsafe {
            let nid = self.build_nid(NIF_ICON | NIF_TIP);
            let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    pub fn re_add(&mut self) {
        self.added = false;
        self.add();
    }

    pub fn remove(&mut self) {
        if !self.added {
            return;
        }
        unsafe {
            let mut nid: NOTIFYICONDATAW = core::mem::zeroed();
            nid.cbSize = core::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
            nid.hWnd = self.hwnd;
            nid.uID = TRAY_ICON_ID;
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        self.added = false;
    }

    unsafe fn build_nid(&self, flags: UINT) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = core::mem::zeroed();
        nid.cbSize = core::mem::size_of::<NOTIFYICONDATAW>() as DWORD;
        nid.hWnd = self.hwnd;
        nid.uID = TRAY_ICON_ID;
        nid.uFlags = flags;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = if self.paused { self.icon_paused } else { self.icon_active };
        let tip_str = if self.paused {
            "DeskBox 已暂停并恢复原桌面（单击恢复收纳）"
        } else {
            "DeskBox 桌面收纳盒（单击显隐 · 右键管理）"
        };
        let tip = to_wide_null(tip_str);
        let n = tip.len().min(nid.szTip.len());
        nid.szTip[..n].copy_from_slice(&tip[..n]);
        nid
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        self.remove();
        unsafe {
            if !self.icon_active.is_null() {
                DestroyIcon(self.icon_active);
                self.icon_active = core::ptr::null_mut();
            }
            if !self.icon_paused.is_null() {
                DestroyIcon(self.icon_paused);
                self.icon_paused = core::ptr::null_mut();
            }
        }
    }
}

/// Draw a sleek 32×32 rounded 2×2 bento grid icon (active: vibrant Fluent accent; paused: muted frosted outline).
unsafe fn create_bento_icon(paused: bool) -> HICON {
    let size = 32usize;
    let mut bits_ptr: LPVOID = core::ptr::null_mut();
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: core::mem::size_of::<BITMAPINFOHEADER>() as DWORD,
            biWidth: size as i32,
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [0],
    };

    let hdc = GetDC(core::ptr::null_mut());
    let hbm_color = CreateDIBSection(
        hdc,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        core::ptr::null_mut(),
        0,
    );
    ReleaseDC(core::ptr::null_mut(), hdc);
    if hbm_color.is_null() || bits_ptr.is_null() {
        return core::ptr::null_mut();
    }

    let pixels = core::slice::from_raw_parts_mut(bits_ptr as *mut u32, size * size);
    let tiles: [(f32, f32, f32, f32, f32, (u8, u8, u8, u8)); 4] = if paused {
        [
            (3.0, 3.0, 14.5, 19.0, 3.2, (130, 150, 160, 175)),
            (17.5, 3.0, 29.0, 13.0, 3.0, (110, 155, 162, 172)),
            (17.5, 16.0, 29.0, 29.0, 3.0, (105, 145, 152, 164)),
            (3.0, 22.0, 14.5, 29.0, 2.6, (95, 140, 148, 160)),
        ]
    } else {
        [
            (3.0, 3.0, 14.5, 19.0, 3.2, (245, 96, 205, 255)),
            (17.5, 3.0, 29.0, 13.0, 3.0, (228, 56, 217, 192)),
            (17.5, 16.0, 29.0, 29.0, 3.0, (210, 170, 212, 245)),
            (3.0, 22.0, 14.5, 29.0, 2.6, (205, 138, 226, 200)),
        ]
    };

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let mut out_a = 0f32;
            let mut out_r = 0f32;
            let mut out_g = 0f32;
            let mut out_b = 0f32;

            for &(x0, y0, x1, y1, rad, (ca, cr, cg, cb)) in &tiles {
                let d = sdf_round_rect(px, py, x0, y0, x1, y1, rad);
                let cov = (0.7 - d).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let a = (ca as f32 / 255.0) * cov;
                    out_r = cr as f32 * a + out_r * (1.0 - a);
                    out_g = cg as f32 * a + out_g * (1.0 - a);
                    out_b = cb as f32 * a + out_b * (1.0 - a);
                    out_a = a + out_a * (1.0 - a);
                }
            }

            let ai = (out_a * 255.0 + 0.5).clamp(0.0, 255.0) as u32;
            let ri = out_r.clamp(0.0, 255.0) as u32;
            let gi = out_g.clamp(0.0, 255.0) as u32;
            let bi = out_b.clamp(0.0, 255.0) as u32;
            pixels[y * size + x] = (ai << 24) | (ri << 16) | (gi << 8) | bi;
        }
    }

    let mask_bytes = [0u8; 32 * 4];
    let hbm_mask = CreateBitmap(size as i32, size as i32, 1, 1, mask_bytes.as_ptr().cast());
    let ii = ICONINFO {
        fIcon: TRUE,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = CreateIconIndirect(&ii);
    DeleteObject(hbm_mask);
    DeleteObject(hbm_color);
    hicon
}

#[inline]
fn sdf_round_rect(px: f32, py: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> f32 {
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = (x1 - x0) * 0.5 - r;
    let hy = (y1 - y0) * 0.5 - r;
    let dx = (px - cx).abs() - hx;
    let dy = (py - cy).abs() - hy;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    let outside = fast_sqrt(ox * ox + oy * oy);
    let inside = dx.max(dy).min(0.0);
    outside + inside - r
}

#[inline]
fn fast_sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = if x < 1.0 { 1.0 } else { x };
    for _ in 0..6 {
        g = 0.5 * (g + x / g);
    }
    g
}
