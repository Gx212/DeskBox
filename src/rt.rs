//! Minimal zero-CRT runtime support: Win32 HeapAlloc allocator, memory intrinsics,
//! UTF-8 / UTF-16 helpers, fast hashing, and Explorer-style natural sorting.

use alloc::string::String;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use core::cmp::Ordering;
use core::ffi::c_void;

use crate::ffi::{GetProcessHeap, HeapAlloc, HeapFree, HeapReAlloc};

#[no_mangle]
pub static _fltused: i32 = 0;

pub struct WinHeapAllocator;

unsafe impl GlobalAlloc for WinHeapAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let heap = GetProcessHeap();
        if layout.align() <= 16 {
            HeapAlloc(heap, 0, layout.size()).cast()
        } else {
            // Over-aligned allocation: store original base pointer right before returned ptr.
            let extra = layout.align() + core::mem::size_of::<usize>();
            let raw = HeapAlloc(heap, 0, layout.size() + extra) as usize;
            if raw == 0 {
                return core::ptr::null_mut();
            }
            let aligned = (raw + core::mem::size_of::<usize>() + layout.align() - 1)
                & !(layout.align() - 1);
            *((aligned - core::mem::size_of::<usize>()) as *mut usize) = raw;
            aligned as *mut u8
        }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ptr.is_null() {
            return;
        }
        let heap = GetProcessHeap();
        if layout.align() <= 16 {
            HeapFree(heap, 0, ptr.cast());
        } else {
            let raw = *((ptr as usize - core::mem::size_of::<usize>()) as *const usize);
            HeapFree(heap, 0, raw as *mut c_void);
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if layout.align() <= 16 {
            HeapReAlloc(GetProcessHeap(), 0, ptr.cast(), new_size).cast()
        } else {
            let new_layout = Layout::from_size_align_unchecked(new_size, layout.align());
            let new_ptr = self.alloc(new_layout);
            if !new_ptr.is_null() {
                core::ptr::copy_nonoverlapping(ptr, new_ptr, layout.size().min(new_size));
                self.dealloc(ptr, layout);
            }
            new_ptr
        }
    }
}

#[global_allocator]
static GLOBAL_ALLOC: WinHeapAllocator = WinHeapAllocator;

// ---------------------------------------------------------------------------
// Required compiler memory intrinsics (no CRT linked).
// ---------------------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let mut i = 0;
    while i < n {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
    dst
}

#[no_mangle]
pub unsafe extern "C" fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    if (dst as usize) <= (src as usize) {
        let mut i = 0;
        while i < n {
            *dst.add(i) = *src.add(i);
            i += 1;
        }
    } else {
        let mut i = n;
        while i != 0 {
            i -= 1;
            *dst.add(i) = *src.add(i);
        }
    }
    dst
}

#[no_mangle]
pub unsafe extern "C" fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8 {
    let b = c as u8;
    let mut i = 0;
    while i < n {
        *dst.add(i) = b;
        i += 1;
    }
    dst
}

#[no_mangle]
pub unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let va = *a.add(i);
        let vb = *b.add(i);
        if va != vb {
            return (va as i32) - (vb as i32);
        }
        i += 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn strlen(s: *const u8) -> usize {
    let mut i = 0;
    while *s.add(i) != 0 {
        i += 1;
    }
    i
}

#[no_mangle]
pub extern "C" fn fmaxf(a: f32, b: f32) -> f32 {
    if a.is_nan() { b } else if b.is_nan() { a } else if a > b { a } else { b }
}

#[no_mangle]
pub extern "C" fn fminf(a: f32, b: f32) -> f32 {
    if a.is_nan() { b } else if b.is_nan() { a } else if a < b { a } else { b }
}

// Standard Windows x64 stack-probe routine (`__chkstk`) for frames >= 4 KB.
// Preserves all registers including `rax` (requested byte count).
core::arch::global_asm!(
    ".global __chkstk",
    "__chkstk:",
    "sub rsp, 16",
    "mov [rsp], r10",
    "mov [rsp+8], r11",
    "xor r11, r11",
    "lea r10, [rsp+24]",
    "sub r10, rax",
    "cmovb r10, r11",
    "mov r11, gs:[16]",
    "cmp r10, r11",
    "jae 2f",
    "and r10w, 0xf000",
    "1:",
    "lea r11, [r11-0x1000]",
    "test byte ptr [r11], 0",
    "cmp r10, r11",
    "jne 1b",
    "2:",
    "mov r10, [rsp]",
    "mov r11, [rsp+8]",
    "add rsp, 16",
    "ret",
);

// ---------------------------------------------------------------------------
// String / UTF-16 helpers
// ---------------------------------------------------------------------------

pub fn to_wide_null(s: &str) -> Vec<u16> {
    let mut out = Vec::with_capacity(s.len() + 1);
    out.extend(s.encode_utf16());
    out.push(0);
    out
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

pub fn from_wide_slice(w: &[u16]) -> String {
    let len = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..len])
}

pub unsafe fn from_wide_ptr(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(core::slice::from_raw_parts(ptr, len))
}

pub fn push_u64(out: &mut String, mut v: u64) {
    if v == 0 {
        out.push('0');
        return;
    }
    let mut buf = [0u8; 20];
    let mut i = 0;
    while v > 0 {
        buf[i] = b'0' + (v % 10) as u8;
        v /= 10;
        i += 1;
    }
    while i > 0 {
        i -= 1;
        out.push(buf[i] as char);
    }
}

#[allow(dead_code)]
pub fn push_i32(out: &mut String, v: i32) {
    if v < 0 {
        out.push('-');
        push_u64(out, (-(v as i64)) as u64);
    } else {
        push_u64(out, v as u64);
    }
}

#[allow(dead_code)]
pub fn parse_i32(s: &str) -> Option<i32> {
    let bytes = s.trim().as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let (neg, rest) = if bytes[0] == b'-' {
        (true, &bytes[1..])
    } else {
        (false, bytes)
    };
    if rest.is_empty() {
        return None;
    }
    let mut acc: i64 = 0;
    for &b in rest {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add((b - b'0') as i64)?;
    }
    if neg {
        acc = -acc;
    }
    i32::try_from(acc).ok()
}

pub fn parse_u64(s: &str) -> Option<u64> {
    let bytes = s.trim().as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut acc: u64 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add((b - b'0') as u64)?;
    }
    Some(acc)
}

#[allow(dead_code)]
pub fn fnv1a_lower(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        let lb = b.to_ascii_lowercase();
        h ^= lb as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn ascii_lower_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii_uppercase() {
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

pub fn eq_ignore_ascii_case(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Extract lowercase file extension without leading dot (empty if none or directory).
pub fn extension_lower(name: &str, is_dir: bool) -> String {
    if is_dir {
        return String::new();
    }
    match name.rfind('.') {
        Some(idx) if idx > 0 && idx + 1 < name.len() => ascii_lower_string(&name[idx + 1..]),
        _ => String::new(),
    }
}

/// Explorer-friendly display name (strips `.lnk`/`.url`/`.appref-ms` and redundant shortcut suffixes).
pub fn display_name_for_item(file_name: &str, is_dir: bool) -> String {
    if is_dir {
        return String::from(file_name);
    }
    let mut stem = file_name;
    if let Some(dot) = file_name.rfind('.') {
        if dot > 0 {
            let ext = &file_name[dot + 1..];
            if ext.eq_ignore_ascii_case("lnk")
                || ext.eq_ignore_ascii_case("url")
                || ext.eq_ignore_ascii_case("appref-ms")
            {
                stem = &file_name[..dot];
            }
        }
    }
    // Strip Windows redundant " - 快捷方式" / " - Shortcut" and trailing ".exe" before it.
    if let Some(stripped) = stem.strip_suffix(" - 快捷方式") {
        stem = stripped;
        if let Some(s2) = strip_suffix_ignore_ascii_case(stem, ".exe") {
            stem = s2;
        }
    } else if let Some(stripped) = strip_suffix_ignore_ascii_case(stem, " - shortcut") {
        stem = stripped;
        if let Some(s2) = strip_suffix_ignore_ascii_case(stem, ".exe") {
            stem = s2;
        }
    }
    String::from(stem)
}

fn strip_suffix_ignore_ascii_case<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    if s.len() >= suffix.len() {
        let cut = s.len() - suffix.len();
        if s.is_char_boundary(cut) && s[cut..].eq_ignore_ascii_case(suffix) {
            return Some(&s[..cut]);
        }
    }
    None
}

/// Format compact relative age from FILETIME (100ns ticks since 1601) for list view metadata.
pub fn format_relative_age(now_ft: u64, file_ft: u64) -> String {
    if file_ft == 0 || now_ft <= file_ft {
        return String::from("刚刚");
    }
    let diff_sec = (now_ft - file_ft) / 10_000_000;
    if diff_sec < 60 {
        String::from("刚刚")
    } else if diff_sec < 3600 {
        let mut s = String::new();
        push_u64(&mut s, diff_sec / 60);
        s.push_str("分钟前");
        s
    } else if diff_sec < 86400 {
        let mut s = String::new();
        push_u64(&mut s, diff_sec / 3600);
        s.push_str("小时前");
        s
    } else {
        let mut s = String::new();
        push_u64(&mut s, diff_sec / 86400);
        s.push_str("天前");
        s
    }
}

/// Explorer-style natural case-insensitive comparison (`file2` < `file10`).
pub fn cmp_natural(a: &str, b: &str) -> Ordering {
    let mut ia = a.chars().peekable();
    let mut ib = b.chars().peekable();
    loop {
        match (ia.peek().copied(), ib.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(ca), Some(cb)) => {
                if ca.is_ascii_digit() && cb.is_ascii_digit() {
                    let mut na: u64 = 0;
                    let mut nb: u64 = 0;
                    let mut la = 0usize;
                    let mut lb = 0usize;
                    while let Some(&d) = ia.peek() {
                        if !d.is_ascii_digit() {
                            break;
                        }
                        ia.next();
                        na = na.saturating_mul(10).saturating_add((d as u8 - b'0') as u64);
                        la += 1;
                    }
                    while let Some(&d) = ib.peek() {
                        if !d.is_ascii_digit() {
                            break;
                        }
                        ib.next();
                        nb = nb.saturating_mul(10).saturating_add((d as u8 - b'0') as u64);
                        lb += 1;
                    }
                    match na.cmp(&nb) {
                        Ordering::Equal => match la.cmp(&lb) {
                            Ordering::Equal => continue,
                            other => return other,
                        },
                        other => return other,
                    }
                } else {
                    ia.next();
                    ib.next();
                    let lca = ca.to_ascii_lowercase();
                    let lcb = cb.to_ascii_lowercase();
                    match lca.cmp(&lcb) {
                        Ordering::Equal => continue,
                        other => return other,
                    }
                }
            }
        }
    }
}

/// Simple exponential smoothing helper without libm dependency.
#[inline]
pub fn smooth_factor(speed: f32, dt: f32) -> f32 {
    let x = (speed * dt).clamp(0.0, 12.0);
    // Fast accurate approximation of 1.0 - exp(-x) via Padé / repeated squaring.
    let e = fast_exp_neg(x);
    (1.0 - e).clamp(0.0, 1.0)
}

#[inline]
pub fn fast_exp_neg(x: f32) -> f32 {
    if x <= 0.0 {
        return 1.0;
    }
    if x >= 12.0 {
        return 0.0;
    }
    // 1 + (-x)/16 repeated power of 16 gives <0.2% error over [0, 8].
    let t = 1.0 - x * 0.0625;
    if t <= 0.0 {
        return 0.0;
    }
    let t2 = t * t;
    let t4 = t2 * t2;
    let t8 = t4 * t4;
    t8 * t8
}

/// Clamp float cleanly.
#[inline]
pub fn clampf(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[inline]
pub fn absf(v: f32) -> f32 {
    if v < 0.0 { -v } else { v }
}

/// Minimal hex/percent escaping for config file values (preserves UTF-8 cleanly).
pub fn config_escape(s: &str) -> String {
    let mut bytes_out = Vec::with_capacity(s.len());
    for &b in s.as_bytes() {
        match b {
            b'%' => bytes_out.extend_from_slice(b"%25"),
            b'|' => bytes_out.extend_from_slice(b"%7C"),
            b'\r' => bytes_out.extend_from_slice(b"%0D"),
            b'\n' => bytes_out.extend_from_slice(b"%0A"),
            b'=' => bytes_out.extend_from_slice(b"%3D"),
            _ => bytes_out.push(b),
        }
    }
    unsafe { String::from_utf8_unchecked(bytes_out) }
}

pub fn config_unescape(s: &str) -> String {
    let src = s.as_bytes();
    let mut out = Vec::with_capacity(src.len());
    let mut i = 0;
    while i < src.len() {
        if src[i] == b'%' && i + 2 < src.len() {
            if let (Some(hi), Some(lo)) = (hex_val(src[i + 1]), hex_val(src[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(src[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
