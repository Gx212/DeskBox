//! Deduplicated low-memory shell icon extraction.
//! Extracts crisp 48x48 icons via `SHGetImageList(SHIL_EXTRALARGE)`, converts to
//! premultiplied BGRA once per unique system icon index (`iIcon`), shares across ALL
//! boxes with zero duplication, and immediately frees all Win32 GDI/HICON handles.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::desktop::DesktopItem;
use crate::ffi::*;
use crate::rt::to_wide_null;

pub struct RawIcon {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>, // premultiplied BGRA8888
}

pub struct IconCache {
    image_list: ComPtr,
    raw: BTreeMap<i32, RawIcon>,
}

impl IconCache {
    pub fn new() -> Self {
        let mut ptr: LPVOID = core::ptr::null_mut();
        let image_list = unsafe {
            if succeeded(SHGetImageList(SHIL_EXTRALARGE, &IID_IImageList, &mut ptr))
                && !ptr.is_null()
            {
                ComPtr::from_raw(ptr)
            } else {
                ComPtr::null()
            }
        };
        Self { image_list, raw: BTreeMap::new() }
    }

    /// Resolve system icon index for an item once on desktop scan/refresh.
    pub fn resolve_index(&self, item: &mut DesktopItem) {
        if item.sys_icon_index >= 0 {
            return;
        }
        unsafe {
            let wp = to_wide_null(&item.full_path);
            let mut sfi: SHFILEINFOW = core::mem::zeroed();
            let r = SHGetFileInfoW(
                wp.as_ptr(),
                0,
                &mut sfi,
                core::mem::size_of::<SHFILEINFOW>() as UINT,
                SHGFI_SYSICONINDEX,
            );
            if r != 0 {
                item.sys_icon_index = sfi.iIcon;
            }
        }
    }

    /// Return cached premultiplied BGRA icon bytes for `iIcon`, extracting lazily on first draw.
    pub fn get_raw(&mut self, i_icon: i32, fallback_path: &str) -> Option<&RawIcon> {
        if i_icon >= 0 && self.raw.contains_key(&i_icon) {
            return self.raw.get(&i_icon);
        }
        let hicon = unsafe {
            let mut h: HICON = core::ptr::null_mut();
            if !self.image_list.is_null() && i_icon >= 0 {
                h = image_list_get_icon(self.image_list.as_ptr(), i_icon, ILD_TRANSPARENT);
            }
            if h.is_null() {
                let wp = to_wide_null(fallback_path);
                let mut sfi: SHFILEINFOW = core::mem::zeroed();
                if SHGetFileInfoW(
                    wp.as_ptr(),
                    0,
                    &mut sfi,
                    core::mem::size_of::<SHFILEINFOW>() as UINT,
                    SHGFI_ICON | SHGFI_LARGEICON,
                ) != 0
                {
                    h = sfi.hIcon;
                }
            }
            h
        };
        if hicon.is_null() {
            return None;
        }
        let decoded = unsafe {
            let r = hicon_to_premul_bgra(hicon);
            DestroyIcon(hicon);
            r
        }?;
        if i_icon >= 0 {
            self.raw.insert(i_icon, decoded);
            self.raw.get(&i_icon)
        } else {
            None
        }
    }

    /// Drop cached raw icons no longer referenced by any desktop item.
    pub fn prune_unused(&mut self, items: &[DesktopItem]) {
        self.raw
            .retain(|&idx, _| items.iter().any(|it| it.sys_icon_index == idx));
    }
}

unsafe fn hicon_to_premul_bgra(hicon: HICON) -> Option<RawIcon> {
    let mut ii: ICONINFO = core::mem::zeroed();
    if GetIconInfo(hicon, &mut ii) == 0 {
        return None;
    }

    let mut result = None;
    if !ii.hbmColor.is_null() {
        let mut bm: BITMAP = core::mem::zeroed();
        if GetObjectW(
            ii.hbmColor,
            core::mem::size_of::<BITMAP>() as i32,
            (&mut bm as *mut BITMAP).cast(),
        ) != 0
            && bm.bmWidth > 0
            && bm.bmHeight > 0
            && bm.bmWidth <= 256
            && bm.bmHeight <= 256
        {
            let w = bm.bmWidth as usize;
            let h = bm.bmHeight as usize;
            let mut pixels = vec![0u8; w * h * 4];
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: core::mem::size_of::<BITMAPINFOHEADER>() as DWORD,
                    biWidth: bm.bmWidth,
                    biHeight: -bm.bmHeight, // top-down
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
            let got = GetDIBits(
                hdc,
                ii.hbmColor,
                0,
                h as UINT,
                pixels.as_mut_ptr().cast(),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if got > 0 {
                // Detect legacy icons whose color bitmap alpha channel is all zero.
                let mut any_alpha = false;
                for px in pixels.chunks_exact(4) {
                    if px[3] != 0 {
                        any_alpha = true;
                        break;
                    }
                }
                if !any_alpha && !ii.hbmMask.is_null() {
                    let mut mask = vec![0u8; w * h * 4];
                    let mut mbmi = bmi;
                    if GetDIBits(
                        hdc,
                        ii.hbmMask,
                        0,
                        h as UINT,
                        mask.as_mut_ptr().cast(),
                        &mut mbmi,
                        DIB_RGB_COLORS,
                    ) > 0
                    {
                        for i in 0..(w * h) {
                            // Mask white (0xFF) = transparent; black (0x00) = opaque.
                            let a = if mask[i * 4] > 127 { 0u8 } else { 255u8 };
                            pixels[i * 4 + 3] = a;
                        }
                    } else {
                        for px in pixels.chunks_exact_mut(4) {
                            px[3] = 255;
                        }
                    }
                }
                // Premultiply RGB by alpha for Direct2D PREMULTIPLIED mode.
                for px in pixels.chunks_exact_mut(4) {
                    let a = px[3] as u32;
                    if a == 0 {
                        px[0] = 0;
                        px[1] = 0;
                        px[2] = 0;
                    } else if a < 255 {
                        px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
                        px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
                        px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
                    }
                }
                result = Some(RawIcon { width: w as u32, height: h as u32, bgra: pixels });
            }
            ReleaseDC(core::ptr::null_mut(), hdc);
        }
    }

    if !ii.hbmColor.is_null() {
        DeleteObject(ii.hbmColor);
    }
    if !ii.hbmMask.is_null() {
        DeleteObject(ii.hbmMask);
    }
    result
}
