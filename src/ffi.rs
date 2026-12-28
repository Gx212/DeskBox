//! Minimal verified Win32 / DWM / Shell / Direct2D / DirectWrite / GDI / Registry bindings.
//! Linked directly against `windows.0.52.0.lib` with zero runtime dependencies.

#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code, clippy::upper_case_acronyms)]

use core::ffi::c_void;

pub type BOOL = i32;
pub type HRESULT = i32;
pub type ATOM = u16;
pub type WORD = u16;
pub type DWORD = u32;
pub type UINT = u32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type HANDLE = *mut c_void;
pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HICON = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HBITMAP = *mut c_void;
pub type HDC = *mut c_void;
pub type HMENU = *mut c_void;
pub type HKEY = *mut c_void;
pub type HMONITOR = *mut c_void;
pub type COLORREF = u32;
pub type LPVOID = *mut c_void;
pub type LPCVOID = *const c_void;
pub type LPCWSTR = *const u16;
pub type LPWSTR = *mut u16;
pub type LPCSTR = *const u8;

pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;
pub const NULL: *mut c_void = core::ptr::null_mut();
pub const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

#[inline]
pub fn succeeded(hr: HRESULT) -> bool {
    hr >= 0
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct GUID {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const IID_ID2D1Factory: GUID = GUID {
    data1: 0x06152247,
    data2: 0x6f50,
    data3: 0x465a,
    data4: [0x92, 0x45, 0x11, 0x8b, 0xfd, 0x3b, 0x60, 0x07],
};

pub const IID_IDWriteFactory: GUID = GUID {
    data1: 0xb859ee5a,
    data2: 0xd838,
    data3: 0x4b5b,
    data4: [0xa2, 0xe8, 0x1a, 0xdc, 0x7d, 0x93, 0xdb, 0x48],
};

pub const IID_IImageList: GUID = GUID {
    data1: 0x46eb5926,
    data2: 0x582e,
    data3: 0x4017,
    data4: [0x9f, 0xdf, 0xe8, 0x99, 0x8d, 0xaa, 0x09, 0x50],
};

// ---------------------------------------------------------------------------
// Geometry & basic structs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct POINT {
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct RECT {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl RECT {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct SIZE {
    pub cx: i32,
    pub cy: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}

pub type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;

#[repr(C)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: i32,
    pub cbWndExtra: i32,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: LPCWSTR,
    pub lpszClassName: LPCWSTR,
    pub hIconSm: HICON,
}

#[repr(C)]
pub struct WINDOWPOS {
    pub hwnd: HWND,
    pub hwndInsertAfter: HWND,
    pub x: i32,
    pub y: i32,
    pub cx: i32,
    pub cy: i32,
    pub flags: UINT,
}

#[repr(C)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

#[repr(C)]
pub struct MONITORINFO {
    pub cbSize: DWORD,
    pub rcMonitor: RECT,
    pub rcWork: RECT,
    pub dwFlags: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FILETIME {
    pub dwLowDateTime: DWORD,
    pub dwHighDateTime: DWORD,
}

impl FILETIME {
    pub fn to_u64(self) -> u64 {
        ((self.dwHighDateTime as u64) << 32) | (self.dwLowDateTime as u64)
    }
}

#[repr(C)]
pub struct WIN32_FIND_DATAW {
    pub dwFileAttributes: DWORD,
    pub ftCreationTime: FILETIME,
    pub ftLastAccessTime: FILETIME,
    pub ftLastWriteTime: FILETIME,
    pub nFileSizeHigh: DWORD,
    pub nFileSizeLow: DWORD,
    pub dwReserved0: DWORD,
    pub dwReserved1: DWORD,
    pub cFileName: [u16; 260],
    pub cAlternateFileName: [u16; 14],
}

#[repr(C)]
pub struct SHFILEINFOW {
    pub hIcon: HICON,
    pub iIcon: i32,
    pub dwAttributes: DWORD,
    pub szDisplayName: [u16; 260],
    pub szTypeName: [u16; 80],
}

#[repr(C)]
pub struct ICONINFO {
    pub fIcon: BOOL,
    pub xHotspot: DWORD,
    pub yHotspot: DWORD,
    pub hbmMask: HBITMAP,
    pub hbmColor: HBITMAP,
}

#[repr(C)]
pub struct BITMAP {
    pub bmType: i32,
    pub bmWidth: i32,
    pub bmHeight: i32,
    pub bmWidthBytes: i32,
    pub bmPlanes: WORD,
    pub bmBitsPixel: WORD,
    pub bmBits: LPVOID,
}

#[repr(C)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: i32,
    pub biHeight: i32,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: i32,
    pub biYPelsPerMeter: i32,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}

#[repr(C)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [u32; 1],
}

#[repr(C)]
pub struct MARGINS {
    pub cxLeftWidth: i32,
    pub cxRightWidth: i32,
    pub cyTopHeight: i32,
    pub cyBottomHeight: i32,
}

#[repr(C)]
pub struct ACCENT_POLICY {
    pub AccentState: i32,
    pub AccentFlags: DWORD,
    pub GradientColor: DWORD,
    pub AnimationId: DWORD,
}

#[repr(C)]
pub struct WINDOWCOMPOSITIONATTRIBDATA {
    pub Attrib: i32,
    pub pvData: *mut c_void,
    pub cbData: usize,
}

#[repr(C)]
pub struct NOTIFYICONDATAW {
    pub cbSize: DWORD,
    pub hWnd: HWND,
    pub uID: UINT,
    pub uFlags: UINT,
    pub uCallbackMessage: UINT,
    pub hIcon: HICON,
    pub szTip: [u16; 128],
    pub dwState: DWORD,
    pub dwStateMask: DWORD,
    pub szInfo: [u16; 256],
    pub uVersion: UINT,
    pub szInfoTitle: [u16; 64],
    pub dwInfoFlags: DWORD,
    pub guidItem: GUID,
    pub hBalloonIcon: HICON,
}

#[repr(C)]
pub struct SHELLEXECUTEINFOW {
    pub cbSize: DWORD,
    pub fMask: DWORD,
    pub hwnd: HWND,
    pub lpVerb: LPCWSTR,
    pub lpFile: LPCWSTR,
    pub lpParameters: LPCWSTR,
    pub lpDirectory: LPCWSTR,
    pub nShow: i32,
    pub hInstApp: HINSTANCE,
    pub lpIDList: LPVOID,
    pub lpClass: LPCWSTR,
    pub hkeyClass: HKEY,
    pub dwHotKey: DWORD,
    pub hIcon: HANDLE,
    pub hProcess: HANDLE,
}

#[repr(C)]
pub struct SHFILEOPSTRUCTW {
    pub hwnd: HWND,
    pub wFunc: UINT,
    pub pFrom: LPCWSTR,
    pub pTo: LPCWSTR,
    pub fFlags: WORD,
    pub fAnyOperationsAborted: BOOL,
    pub hNameMappings: LPVOID,
    pub lpszProgressTitle: LPCWSTR,
}

#[repr(C)]
pub struct OVERLAPPED {
    pub Internal: usize,
    pub InternalHigh: usize,
    pub Offset: DWORD,
    pub OffsetHigh: DWORD,
    pub hEvent: HANDLE,
}

#[repr(C)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: DWORD,
    pub dwFlags: DWORD,
    pub hwndTrack: HWND,
    pub dwHoverTime: DWORD,
}

#[repr(C)]
pub struct MENUITEMINFOW {
    pub cbSize: UINT,
    pub fMask: UINT,
    pub fType: UINT,
    pub fState: UINT,
    pub wID: UINT,
    pub hSubMenu: HMENU,
    pub hbmpChecked: HBITMAP,
    pub hbmpUnchecked: HBITMAP,
    pub dwItemData: usize,
    pub dwTypeData: LPCWSTR,
    pub cch: UINT,
    pub hbmpItem: HBITMAP,
}

// ---------------------------------------------------------------------------
// Direct2D / DirectWrite structs
// ---------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_COLOR_F {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl From<crate::theme::Rgba> for D2D1_COLOR_F {
    fn from(c: crate::theme::Rgba) -> Self {
        Self { r: c.r, g: c.g, b: c.b, a: c.a }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_POINT_2F {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_RECT_F {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl D2D1_RECT_F {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_ROUNDED_RECT {
    pub rect: D2D1_RECT_F,
    pub radiusX: f32,
    pub radiusY: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_ELLIPSE {
    pub point: D2D1_POINT_2F,
    pub radiusX: f32,
    pub radiusY: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_SIZE_U {
    pub width: u32,
    pub height: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_PIXEL_FORMAT {
    pub format: u32,
    pub alphaMode: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_RENDER_TARGET_PROPERTIES {
    pub rt_type: u32,
    pub pixelFormat: D2D1_PIXEL_FORMAT,
    pub dpiX: f32,
    pub dpiY: f32,
    pub usage: u32,
    pub minLevel: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_HWND_RENDER_TARGET_PROPERTIES {
    pub hwnd: HWND,
    pub pixelSize: D2D1_SIZE_U,
    pub presentOptions: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_BITMAP_PROPERTIES {
    pub pixelFormat: D2D1_PIXEL_FORMAT,
    pub dpiX: f32,
    pub dpiY: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DWRITE_TRIMMING {
    pub granularity: u32,
    pub delimiter: u32,
    pub delimiterCount: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_GRADIENT_STOP {
    pub position: f32,
    pub color: D2D1_COLOR_F,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
    pub startPoint: D2D1_POINT_2F,
    pub endPoint: D2D1_POINT_2F,
}

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

// Window styles & extended styles
pub const WS_POPUP: DWORD = 0x8000_0000;
pub const WS_CHILD: DWORD = 0x4000_0000;
pub const WS_VISIBLE: DWORD = 0x1000_0000;
pub const WS_CLIPCHILDREN: DWORD = 0x0200_0000;
pub const WS_CLIPSIBLINGS: DWORD = 0x0400_0000;
pub const WS_EX_TOOLWINDOW: DWORD = 0x0000_0080;
pub const WS_EX_NOACTIVATE: DWORD = 0x0800_0000;
pub const WS_EX_TOPMOST: DWORD = 0x0000_0008;
pub const ES_AUTOHSCROLL: DWORD = 0x0080;

pub const CS_DBLCLKS: UINT = 0x0008;
pub const CS_HREDRAW: UINT = 0x0002;
pub const CS_VREDRAW: UINT = 0x0001;

// Window messages
pub const WM_DESTROY: UINT = 0x0002;
pub const WM_MOVE: UINT = 0x0003;
pub const WM_SIZE: UINT = 0x0005;
pub const WM_ACTIVATE: UINT = 0x0006;
pub const WM_SETFOCUS: UINT = 0x0007;
pub const WM_KILLFOCUS: UINT = 0x0008;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_QUERYENDSESSION: UINT = 0x0011;
pub const WM_QUIT: UINT = 0x0012;
pub const WM_ERASEBKGND: UINT = 0x0014;
pub const WM_ENDSESSION: UINT = 0x0016;
pub const WM_SETCURSOR: UINT = 0x0020;
pub const WM_MOUSEACTIVATE: UINT = 0x0021;
pub const WM_GETMINMAXINFO: UINT = 0x0024;
pub const WM_WINDOWPOSCHANGING: UINT = 0x0046;
pub const WM_WINDOWPOSCHANGED: UINT = 0x0047;
pub const WM_SETTINGCHANGE: UINT = 0x001A;
pub const WM_DISPLAYCHANGE: UINT = 0x007E;
pub const WM_NCHITTEST: UINT = 0x0084;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const WM_CHAR: UINT = 0x0102;
pub const WM_COMMAND: UINT = 0x0111;
pub const WM_TIMER: UINT = 0x0113;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_LBUTTONDBLCLK: UINT = 0x0203;
pub const WM_RBUTTONDOWN: UINT = 0x0204;
pub const WM_RBUTTONUP: UINT = 0x0205;
pub const WM_MOUSEWHEEL: UINT = 0x020A;
pub const WM_MOUSELEAVE: UINT = 0x02A3;
pub const WM_DPICHANGED: UINT = 0x02E0;
pub const WM_HOTKEY: UINT = 0x0312;
pub const WM_CTLCOLOREDIT: UINT = 0x0133;
pub const WM_APP: UINT = 0x8000;

pub const MA_NOACTIVATE: LRESULT = 3;
pub const HTCLIENT: LRESULT = 1;
pub const HTCAPTION: LRESULT = 2;

pub const VK_RETURN: usize = 0x0D;
pub const VK_ESCAPE: usize = 0x1B;
pub const VK_BACK: usize = 0x08;
pub const VK_F2: usize = 0x71;
pub const VK_F5: usize = 0x74;
pub const VK_CONTROL: i32 = 0x11;

pub const MOD_ALT: UINT = 0x0001;
pub const MOD_CONTROL: UINT = 0x0002;
pub const MOD_NOREPEAT: UINT = 0x4000;

// ShowWindow & SetWindowPos
pub const SW_HIDE: i32 = 0;
pub const SW_SHOWNORMAL: i32 = 1;
pub const SW_SHOW: i32 = 5;
pub const SW_SHOWNOACTIVATE: i32 = 4;

pub const HWND_BOTTOM: HWND = 1isize as HWND;
pub const HWND_TOP: HWND = 0isize as HWND;
pub const HWND_NOTOPMOST: HWND = -2isize as HWND;
pub const SWP_NOSIZE: UINT = 0x0001;
pub const SWP_NOMOVE: UINT = 0x0002;
pub const SWP_NOZORDER: UINT = 0x0004;
pub const SWP_NOACTIVATE: UINT = 0x0010;
pub const SWP_FRAMECHANGED: UINT = 0x0020;
pub const SWP_SHOWWINDOW: UINT = 0x0040;
pub const SWP_HIDEWINDOW: UINT = 0x0080;
pub const SWP_NOCOPYBITS: UINT = 0x0100;

pub const GWLP_HWNDPARENT: i32 = -8;
pub const GWLP_USERDATA: i32 = -21;

pub const MONITOR_DEFAULTTOPRIMARY: DWORD = 1;
pub const MONITOR_DEFAULTTONEAREST: DWORD = 2;
pub const MDT_EFFECTIVE_DPI: i32 = 0;

// Cursors
pub const IDC_ARROW: usize = 32512;
pub const IDC_HAND: usize = 32649;
pub const IDC_SIZENS: usize = 32645;
pub const IDC_SIZEWE: usize = 32644;
pub const IDC_SIZENWSE: usize = 32642;
pub const IDC_SIZENESW: usize = 32643;
pub const IDC_SIZEALL: usize = 32646;

// TrackMouseEvent
pub const TME_LEAVE: DWORD = 0x0000_0002;

// DWM
pub const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
pub const DWMWA_BORDER_COLOR: DWORD = 34;
pub const DWMWCP_ROUND: u32 = 2;
pub const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;

// SetWindowCompositionAttribute
pub const WCA_ACCENT_POLICY: i32 = 19;
pub const ACCENT_ENABLE_BLURBEHIND: i32 = 3;
pub const ACCENT_ENABLE_ACRYLICBLURBEHIND: i32 = 4;

// Direct2D & DirectWrite constants
pub const D2D1_FACTORY_TYPE_SINGLE_THREADED: u32 = 0;
pub const DWRITE_FACTORY_TYPE_SHARED: u32 = 0;
pub const D2D1_RENDER_TARGET_TYPE_DEFAULT: u32 = 0;
pub const D2D1_RENDER_TARGET_TYPE_SOFTWARE: u32 = 1;
pub const DXGI_FORMAT_B8G8R8A8_UNORM: u32 = 87;
pub const D2D1_ALPHA_MODE_PREMULTIPLIED: u32 = 1;
pub const D2D1_PRESENT_OPTIONS_NONE: u32 = 0;
pub const D2D1_ANTIALIAS_MODE_PER_PRIMITIVE: u32 = 0;
pub const D2D1_ANTIALIAS_MODE_ALIASED: u32 = 1;
pub const D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE: u32 = 2;
pub const D2D1_BITMAP_INTERPOLATION_MODE_LINEAR: u32 = 1;
pub const D2D1_DRAW_TEXT_OPTIONS_CLIP: u32 = 0x0000_0002;
pub const D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT: u32 = 0x0000_0004;
pub const D2D1_EXTEND_MODE_CLAMP: u32 = 0;
pub const D2D1_GAMMA_2_2: u32 = 0;
pub const D2DERR_RECREATE_TARGET: HRESULT = 0x8899_000Cu32 as i32;

pub const DWRITE_FONT_WEIGHT_NORMAL: u32 = 400;
pub const DWRITE_FONT_WEIGHT_MEDIUM: u32 = 500;
pub const DWRITE_FONT_WEIGHT_SEMI_BOLD: u32 = 600;
pub const DWRITE_FONT_STYLE_NORMAL: u32 = 0;
pub const DWRITE_FONT_STRETCH_NORMAL: u32 = 5;
pub const DWRITE_TEXT_ALIGNMENT_LEADING: u32 = 0;
pub const DWRITE_TEXT_ALIGNMENT_CENTER: u32 = 2;
pub const DWRITE_PARAGRAPH_ALIGNMENT_NEAR: u32 = 0;
pub const DWRITE_PARAGRAPH_ALIGNMENT_CENTER: u32 = 2;
pub const DWRITE_WORD_WRAPPING_WRAP: u32 = 0;
pub const DWRITE_WORD_WRAPPING_NO_WRAP: u32 = 1;
pub const DWRITE_TRIMMING_GRANULARITY_CHARACTER: u32 = 1;

// Shell / Icons / Tray
pub const SHGFI_ICON: DWORD = 0x0000_0100;
pub const SHGFI_LARGEICON: DWORD = 0x0000_0000;
pub const SHGFI_SYSICONINDEX: DWORD = 0x0000_4000;
pub const SHGFI_USEFILEATTRIBUTES: DWORD = 0x0000_0010;
pub const SHIL_EXTRALARGE: i32 = 2;
pub const ILD_TRANSPARENT: u32 = 0x0000_0001;

pub const NIM_ADD: DWORD = 0;
pub const NIM_MODIFY: DWORD = 1;
pub const NIM_DELETE: DWORD = 2;
pub const NIF_MESSAGE: UINT = 0x01;
pub const NIF_ICON: UINT = 0x02;
pub const NIF_TIP: UINT = 0x04;

pub const FO_DELETE: UINT = 3;
pub const FOF_ALLOWUNDO: WORD = 0x0040;
pub const SEE_MASK_INVOKEIDLIST: DWORD = 0x0000_000C;

// Menu
pub const MF_STRING: UINT = 0x0000;
pub const MF_SEPARATOR: UINT = 0x0800;
pub const MF_CHECKED: UINT = 0x0008;
pub const MF_GRAYED: UINT = 0x0001;
pub const MF_POPUP: UINT = 0x0010;
pub const TPM_RIGHTBUTTON: UINT = 0x0002;
pub const TPM_RETURNCMD: UINT = 0x0100;
pub const TPM_NONOTIFY: UINT = 0x0080;
pub const TPM_BOTTOMALIGN: UINT = 0x0020;

// Files & Watcher
pub const FILE_ATTRIBUTE_HIDDEN: DWORD = 0x02;
pub const FILE_ATTRIBUTE_SYSTEM: DWORD = 0x04;
pub const FILE_ATTRIBUTE_DIRECTORY: DWORD = 0x10;
pub const FILE_ATTRIBUTE_NORMAL: DWORD = 0x80;
pub const INVALID_FILE_ATTRIBUTES: DWORD = 0xFFFF_FFFF;
pub const GENERIC_READ: DWORD = 0x8000_0000;
pub const GENERIC_WRITE: DWORD = 0x4000_0000;
pub const FILE_LIST_DIRECTORY: DWORD = 0x0001;
pub const FILE_SHARE_READ: DWORD = 0x0001;
pub const FILE_SHARE_WRITE: DWORD = 0x0002;
pub const FILE_SHARE_DELETE: DWORD = 0x0004;
pub const OPEN_EXISTING: DWORD = 3;
pub const CREATE_ALWAYS: DWORD = 2;
pub const FILE_FLAG_BACKUP_SEMANTICS: DWORD = 0x0200_0000;
pub const FILE_FLAG_OVERLAPPED: DWORD = 0x4000_0000;
pub const FILE_NOTIFY_CHANGE_FILE_NAME: DWORD = 0x0001;
pub const FILE_NOTIFY_CHANGE_DIR_NAME: DWORD = 0x0002;
pub const FILE_NOTIFY_CHANGE_SIZE: DWORD = 0x0008;
pub const FILE_NOTIFY_CHANGE_LAST_WRITE: DWORD = 0x0010;
pub const MOVEFILE_REPLACE_EXISTING: DWORD = 0x0001;
pub const WAIT_OBJECT_0: DWORD = 0;
pub const WAIT_TIMEOUT: DWORD = 258;
pub const ERROR_IO_PENDING: DWORD = 997;
pub const ERROR_ALREADY_EXISTS: DWORD = 183;

// Registry
pub const HKEY_CURRENT_USER: HKEY = 0x8000_0001u32 as usize as HKEY;
pub const KEY_READ: DWORD = 0x20019;
pub const KEY_WRITE: DWORD = 0x20006;
pub const REG_SZ: DWORD = 1;
pub const REG_DWORD: DWORD = 4;

// COM
pub const COINIT_APARTMENTTHREADED: DWORD = 0x2;

// Clipboard
pub const CF_UNICODETEXT: UINT = 13;
pub const GMEM_MOVEABLE: UINT = 0x0002;

// GDI
pub const BI_RGB: DWORD = 0;
pub const DIB_RGB_COLORS: UINT = 0;
pub const SRCCOPY: DWORD = 0x00CC_0020;

// DrawTextW flags
pub const DT_LEFT: UINT = 0x0000_0000;
pub const DT_CENTER: UINT = 0x0000_0001;
pub const DT_RIGHT: UINT = 0x0000_0002;
pub const DT_VCENTER: UINT = 0x0000_0004;
pub const DT_WORDBREAK: UINT = 0x0000_0010;
pub const DT_SINGLELINE: UINT = 0x0000_0020;
pub const DT_NOPREFIX: UINT = 0x0000_0800;
pub const DT_EDITCONTROL: UINT = 0x0000_2000;
pub const DT_END_ELLIPSIS: UINT = 0x0000_8000;

// Explorer desktop icon toggle command
pub const WM_COMMAND_TOGGLE_ICONS: WPARAM = 0x7402;

// ---------------------------------------------------------------------------
// External Win32 imports (all satisfied by windows.0.52.0.lib)
// ---------------------------------------------------------------------------

#[link(name = "windows.0.52.0")]
extern "system" {
    // Kernel32
    pub fn GetProcessHeap() -> HANDLE;
    pub fn HeapAlloc(hHeap: HANDLE, dwFlags: DWORD, dwBytes: usize) -> LPVOID;
    pub fn HeapReAlloc(hHeap: HANDLE, dwFlags: DWORD, lpMem: LPVOID, dwBytes: usize) -> LPVOID;
    pub fn HeapFree(hHeap: HANDLE, dwFlags: DWORD, lpMem: LPVOID) -> BOOL;
    pub fn ExitProcess(uExitCode: UINT) -> !;
    pub fn GetModuleHandleW(lpModuleName: LPCWSTR) -> HMODULE;
    pub fn GetModuleFileNameW(hModule: HMODULE, lpFilename: LPWSTR, nSize: DWORD) -> DWORD;
    pub fn GetCommandLineW() -> LPWSTR;
    pub fn GetProcAddress(hModule: HMODULE, lpProcName: LPCSTR) -> LPVOID;
    pub fn LoadLibraryW(lpLibFileName: LPCWSTR) -> HMODULE;
    pub fn GetEnvironmentVariableW(lpName: LPCWSTR, lpBuffer: LPWSTR, nSize: DWORD) -> DWORD;
    pub fn GetLastError() -> DWORD;
    pub fn GetTickCount64() -> u64;
    pub fn GetSystemTimeAsFileTime(lpSystemTimeAsFileTime: *mut FILETIME);
    pub fn GetFileAttributesW(lpFileName: LPCWSTR) -> DWORD;
    pub fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub fn CreateMutexW(lpMutexAttributes: LPVOID, bInitialOwner: BOOL, lpName: LPCWSTR) -> HANDLE;
    pub fn CreateEventW(
        lpEventAttributes: LPVOID,
        bManualReset: BOOL,
        bInitialState: BOOL,
        lpName: LPCWSTR,
    ) -> HANDLE;
    pub fn SetEvent(hEvent: HANDLE) -> BOOL;
    pub fn ResetEvent(hEvent: HANDLE) -> BOOL;
    pub fn CreateThread(
        lpThreadAttributes: LPVOID,
        dwStackSize: usize,
        lpStartAddress: unsafe extern "system" fn(LPVOID) -> DWORD,
        lpParameter: LPVOID,
        dwCreationFlags: DWORD,
        lpThreadId: *mut DWORD,
    ) -> HANDLE;
    pub fn WaitForSingleObject(hHandle: HANDLE, dwMilliseconds: DWORD) -> DWORD;
    pub fn WaitForMultipleObjects(
        nCount: DWORD,
        lpHandles: *const HANDLE,
        bWaitAll: BOOL,
        dwMilliseconds: DWORD,
    ) -> DWORD;
    pub fn CancelIo(hFile: HANDLE) -> BOOL;
    pub fn GetOverlappedResult(
        hFile: HANDLE,
        lpOverlapped: *const OVERLAPPED,
        lpNumberOfBytesTransferred: *mut DWORD,
        bWait: BOOL,
    ) -> BOOL;
    pub fn CreateFileW(
        lpFileName: LPCWSTR,
        dwDesiredAccess: DWORD,
        dwShareMode: DWORD,
        lpSecurityAttributes: LPVOID,
        dwCreationDisposition: DWORD,
        dwFlagsAndAttributes: DWORD,
        hTemplateFile: HANDLE,
    ) -> HANDLE;
    pub fn ReadFile(
        hFile: HANDLE,
        lpBuffer: LPVOID,
        nNumberOfBytesToRead: DWORD,
        lpNumberOfBytesRead: *mut DWORD,
        lpOverlapped: *mut OVERLAPPED,
    ) -> BOOL;
    pub fn WriteFile(
        hFile: HANDLE,
        lpBuffer: LPCVOID,
        nNumberOfBytesToWrite: DWORD,
        lpNumberOfBytesWritten: *mut DWORD,
        lpOverlapped: *mut OVERLAPPED,
    ) -> BOOL;
    pub fn GetFileSizeEx(hFile: HANDLE, lpFileSize: *mut i64) -> BOOL;
    pub fn CreateDirectoryW(lpPathName: LPCWSTR, lpSecurityAttributes: LPVOID) -> BOOL;
    pub fn MoveFileExW(lpExistingFileName: LPCWSTR, lpNewFileName: LPCWSTR, dwFlags: DWORD) -> BOOL;
    pub fn FindFirstFileW(lpFileName: LPCWSTR, lpFindFileData: *mut WIN32_FIND_DATAW) -> HANDLE;
    pub fn FindNextFileW(hFindFile: HANDLE, lpFindFileData: *mut WIN32_FIND_DATAW) -> BOOL;
    pub fn FindClose(hFindFile: HANDLE) -> BOOL;
    pub fn ReadDirectoryChangesW(
        hDirectory: HANDLE,
        lpBuffer: LPVOID,
        nBufferLength: DWORD,
        bWatchSubtree: BOOL,
        dwNotifyFilter: DWORD,
        lpBytesReturned: *mut DWORD,
        lpOverlapped: *mut OVERLAPPED,
        lpCompletionRoutine: LPVOID,
    ) -> BOOL;
    pub fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HANDLE;
    pub fn GlobalLock(hMem: HANDLE) -> LPVOID;
    pub fn GlobalUnlock(hMem: HANDLE) -> BOOL;
    pub fn GlobalFree(hMem: HANDLE) -> HANDLE;
    pub fn SetProcessWorkingSetSize(
        hProcess: HANDLE,
        dwMinimumWorkingSetSize: usize,
        dwMaximumWorkingSetSize: usize,
    ) -> BOOL;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn LocalFree(hMem: HANDLE) -> HANDLE;
    pub fn Sleep(dwMilliseconds: DWORD);

    // User32
    pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    pub fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: LPCWSTR,
        lpWindowName: LPCWSTR,
        dwStyle: DWORD,
        x: i32,
        y: i32,
        nWidth: i32,
        nHeight: i32,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: LPVOID,
    ) -> HWND;
    pub fn DestroyWindow(hWnd: HWND) -> BOOL;
    pub fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn ShowWindow(hWnd: HWND, nCmdShow: i32) -> BOOL;
    pub fn UpdateWindow(hWnd: HWND) -> BOOL;
    pub fn IsWindow(hWnd: HWND) -> BOOL;
    pub fn IsWindowVisible(hWnd: HWND) -> BOOL;
    pub fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    pub fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn PostQuitMessage(nExitCode: i32);
    pub fn RegisterWindowMessageW(lpString: LPCWSTR) -> UINT;
    pub fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: LPVOID) -> usize;
    pub fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    pub fn SetWindowPos(
        hWnd: HWND,
        hWndInsertAfter: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> BOOL;
    pub fn BeginDeferWindowPos(nNumWindows: i32) -> HANDLE;
    pub fn DeferWindowPos(
        hWinPosInfo: HANDLE,
        hWnd: HWND,
        hWndInsertAfter: HWND,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        uFlags: UINT,
    ) -> HANDLE;
    pub fn EndDeferWindowPos(hWinPosInfo: HANDLE) -> BOOL;
    pub fn GetWindowRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn ClientToScreen(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
    pub fn ScreenToClient(hWnd: HWND, lpPoint: *mut POINT) -> BOOL;
    pub fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub fn SetCapture(hWnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
    pub fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    pub fn SetForegroundWindow(hWnd: HWND) -> BOOL;
    pub fn SetFocus(hWnd: HWND) -> HWND;
    pub fn GetFocus() -> HWND;
    pub fn GetWindowLongPtrW(hWnd: HWND, nIndex: i32) -> isize;
    pub fn SetWindowLongPtrW(hWnd: HWND, nIndex: i32, dwNewLong: isize) -> isize;
    pub fn FindWindowW(lpClassName: LPCWSTR, lpWindowName: LPCWSTR) -> HWND;
    pub fn FindWindowExW(
        hWndParent: HWND,
        hWndChildAfter: HWND,
        lpszClass: LPCWSTR,
        lpszWindow: LPCWSTR,
    ) -> HWND;
    pub fn EnumWindows(
        lpEnumFunc: unsafe extern "system" fn(HWND, LPARAM) -> BOOL,
        lParam: LPARAM,
    ) -> BOOL;
    pub fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: LPCWSTR) -> HCURSOR;
    pub fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    pub fn MonitorFromPoint(pt: POINT, dwFlags: DWORD) -> HMONITOR;
    pub fn MonitorFromWindow(hwnd: HWND, dwFlags: DWORD) -> HMONITOR;
    pub fn GetMonitorInfoW(hMonitor: HMONITOR, lpmi: *mut MONITORINFO) -> BOOL;
    pub fn GetDpiForWindow(hwnd: HWND) -> UINT;
    pub fn GetKeyState(nVirtKey: i32) -> i16;
    pub fn RegisterHotKey(hWnd: HWND, id: i32, fsModifiers: UINT, vk: UINT) -> BOOL;
    pub fn UnregisterHotKey(hWnd: HWND, id: i32) -> BOOL;
    pub fn CreatePopupMenu() -> HMENU;
    pub fn DestroyMenu(hMenu: HMENU) -> BOOL;
    pub fn AppendMenuW(hMenu: HMENU, uFlags: UINT, uIDNewItem: usize, lpNewItem: LPCWSTR) -> BOOL;
    pub fn InsertMenuItemW(
        hmenu: HMENU,
        item: UINT,
        fByPosition: BOOL,
        lpmi: *const MENUITEMINFOW,
    ) -> BOOL;
    pub fn TrackPopupMenu(
        hMenu: HMENU,
        uFlags: UINT,
        x: i32,
        y: i32,
        nReserved: i32,
        hWnd: HWND,
        prcRect: *const RECT,
    ) -> BOOL;
    pub fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn SetClipboardData(uFormat: UINT, hMem: HANDLE) -> HANDLE;
    pub fn CloseClipboard() -> BOOL;
    pub fn GetDC(hWnd: HWND) -> HDC;
    pub fn ReleaseDC(hWnd: HWND, hDC: HDC) -> i32;
    pub fn CreateIconIndirect(piconinfo: *const ICONINFO) -> HICON;
    pub fn DestroyIcon(hIcon: HICON) -> BOOL;
    pub fn GetIconInfo(hIcon: HICON, piconinfo: *mut ICONINFO) -> BOOL;
    pub fn GetWindowTextW(hWnd: HWND, lpString: LPWSTR, nMaxCount: i32) -> i32;
    pub fn SetWindowTextW(hWnd: HWND, lpString: LPCWSTR) -> BOOL;
    pub fn SendMessageTimeoutW(
        hWnd: HWND,
        Msg: UINT,
        wParam: WPARAM,
        lParam: LPARAM,
        fuFlags: UINT,
        uTimeout: UINT,
        lpdwResult: *mut usize,
    ) -> LRESULT;
    pub fn MessageBoxW(hWnd: HWND, lpText: LPCWSTR, lpCaption: LPCWSTR, uType: UINT) -> i32;

    // GDI32
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn SelectObject(hdc: HDC, h: HANDLE) -> HANDLE;
    pub fn BitBlt(
        hdc: HDC,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdcSrc: HDC,
        x1: i32,
        y1: i32,
        rop: DWORD,
    ) -> BOOL;
    pub fn SetBkMode(hdc: HDC, mode: i32) -> i32;
    pub fn DrawTextW(
        hdc: HDC,
        lpchText: LPCWSTR,
        cchText: i32,
        lprc: *mut RECT,
        format: UINT,
    ) -> i32;
    pub fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppvBits: *mut LPVOID,
        hSection: HANDLE,
        offset: DWORD,
    ) -> HBITMAP;
    pub fn CreateBitmap(
        nWidth: i32,
        nHeight: i32,
        nPlanes: UINT,
        nBitCount: UINT,
        lpBits: LPCVOID,
    ) -> HBITMAP;
    pub fn GetObjectW(h: HANDLE, c: i32, pv: LPVOID) -> i32;
    pub fn GetDIBits(
        hdc: HDC,
        hbm: HBITMAP,
        start: UINT,
        cLines: UINT,
        lpvBits: LPVOID,
        lpbmi: *mut BITMAPINFO,
        usage: UINT,
    ) -> i32;
    pub fn DeleteObject(ho: HANDLE) -> BOOL;
    pub fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    pub fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn SetBkColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn CreateFontW(
        cHeight: i32,
        cWidth: i32,
        cEscapement: i32,
        cOrientation: i32,
        cWeight: i32,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: LPCWSTR,
    ) -> HANDLE;

    // DWM
    pub fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: LPCVOID,
        cbAttribute: DWORD,
    ) -> HRESULT;
    pub fn DwmExtendFrameIntoClientArea(hwnd: HWND, pMarInset: *const MARGINS) -> HRESULT;

    // Shell32
    pub fn SHGetFileInfoW(
        pszPath: LPCWSTR,
        dwFileAttributes: DWORD,
        psfi: *mut SHFILEINFOW,
        cbFileInfo: UINT,
        uFlags: UINT,
    ) -> usize;
    pub fn SHGetImageList(iImageList: i32, riid: *const GUID, ppvObj: *mut LPVOID) -> HRESULT;
    pub fn Shell_NotifyIconW(dwMessage: DWORD, lpData: *const NOTIFYICONDATAW) -> BOOL;
    pub fn ShellExecuteW(
        hwnd: HWND,
        lpOperation: LPCWSTR,
        lpFile: LPCWSTR,
        lpParameters: LPCWSTR,
        lpDirectory: LPCWSTR,
        nShowCmd: i32,
    ) -> HINSTANCE;
    pub fn ShellExecuteExW(pExecInfo: *mut SHELLEXECUTEINFOW) -> BOOL;
    pub fn SHFileOperationW(lpFileOp: *mut SHFILEOPSTRUCTW) -> i32;
    pub fn SHChangeNotify(wEventId: i32, uFlags: UINT, dwItem1: LPCVOID, dwItem2: LPCVOID);

    // Ole32
    pub fn CoInitializeEx(pvReserved: LPVOID, dwCoInit: DWORD) -> HRESULT;
    pub fn CoUninitialize();

    // Advapi32 (Registry)
    pub fn RegOpenKeyExW(
        hKey: HKEY,
        lpSubKey: LPCWSTR,
        ulOptions: DWORD,
        samDesired: DWORD,
        phkResult: *mut HKEY,
    ) -> i32;
    pub fn RegCreateKeyExW(
        hKey: HKEY,
        lpSubKey: LPCWSTR,
        Reserved: DWORD,
        lpClass: LPWSTR,
        dwOptions: DWORD,
        samDesired: DWORD,
        lpSecurityAttributes: LPVOID,
        phkResult: *mut HKEY,
        lpdwDisposition: *mut DWORD,
    ) -> i32;
    pub fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: LPCWSTR,
        lpReserved: *mut DWORD,
        lpType: *mut DWORD,
        lpData: *mut u8,
        lpcbData: *mut DWORD,
    ) -> i32;
    pub fn RegSetValueExW(
        hKey: HKEY,
        lpValueName: LPCWSTR,
        Reserved: DWORD,
        dwType: DWORD,
        lpData: *const u8,
        cbData: DWORD,
    ) -> i32;
    pub fn RegDeleteValueW(hKey: HKEY, lpValueName: LPCWSTR) -> i32;
    pub fn RegCloseKey(hKey: HKEY) -> i32;
}

// ---------------------------------------------------------------------------
// Dynamic user32/shcore helpers (guaranteed safe across Windows versions)
// ---------------------------------------------------------------------------

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WINDOWCOMPOSITIONATTRIBDATA) -> BOOL;
type SetProcessDpiAwarenessContextFn = unsafe extern "system" fn(isize) -> BOOL;
type GetDpiForMonitorFn =
    unsafe extern "system" fn(HMONITOR, i32, *mut UINT, *mut UINT) -> HRESULT;

pub unsafe fn enable_per_monitor_dpi_v2() {
    let user32 = LoadLibraryW(crate::rt::to_wide_null("user32.dll").as_ptr());
    if !user32.is_null() {
        let p = GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr());
        if !p.is_null() {
            let f: SetProcessDpiAwarenessContextFn = core::mem::transmute(p);
            // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
            let _ = f(-4isize);
        }
    }
}

pub unsafe fn apply_acrylic_backdrop(hwnd: HWND, tint_abgr: u32, use_acrylic: bool) -> bool {
    let user32 = GetModuleHandleW(crate::rt::to_wide_null("user32.dll").as_ptr());
    if user32.is_null() {
        return false;
    }
    let p = GetProcAddress(user32, b"SetWindowCompositionAttribute\0".as_ptr());
    if p.is_null() {
        return false;
    }
    let f: SetWindowCompositionAttributeFn = core::mem::transmute(p);
    let mut policy = ACCENT_POLICY {
        AccentState: if use_acrylic {
            ACCENT_ENABLE_ACRYLICBLURBEHIND
        } else {
            ACCENT_ENABLE_BLURBEHIND
        },
        AccentFlags: 2, // DrawLeft/Top/Right/Bottom borders controlled via D2D
        GradientColor: tint_abgr,
        AnimationId: 0,
    };
    let mut data = WINDOWCOMPOSITIONATTRIBDATA {
        Attrib: WCA_ACCENT_POLICY,
        pvData: (&mut policy as *mut ACCENT_POLICY).cast(),
        cbData: core::mem::size_of::<ACCENT_POLICY>(),
    };
    f(hwnd, &mut data) != 0
}

pub unsafe fn get_monitor_dpi(hmon: HMONITOR) -> u32 {
    let shcore = LoadLibraryW(crate::rt::to_wide_null("shcore.dll").as_ptr());
    if !shcore.is_null() {
        let p = GetProcAddress(shcore, b"GetDpiForMonitor\0".as_ptr());
        if !p.is_null() {
            let f: GetDpiForMonitorFn = core::mem::transmute(p);
            let mut dx = 96u32;
            let mut dy = 96u32;
            if succeeded(f(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy)) && dx > 0 {
                return dx;
            }
        }
    }
    96
}

/// Enable dark-mode native context menus on Windows 10 1903+ / Windows 11.
/// Uses undocumented uxtheme ordinals 135 (`SetPreferredAppMode`) & 136 (`FlushMenuThemes`).
pub unsafe fn enable_dark_context_menus() {
    let uxtheme = LoadLibraryW(crate::rt::to_wide_null("uxtheme.dll").as_ptr());
    if !uxtheme.is_null() {
        let p135 = GetProcAddress(uxtheme, 135usize as LPCSTR);
        if !p135.is_null() {
            let set_mode: unsafe extern "system" fn(i32) -> i32 = core::mem::transmute(p135);
            let _ = set_mode(2); // ForceDark
        }
        let p136 = GetProcAddress(uxtheme, 136usize as LPCSTR);
        if !p136.is_null() {
            let flush: unsafe extern "system" fn() = core::mem::transmute(p136);
            flush();
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal safe COM wrapper & vtable invocation helpers
// ---------------------------------------------------------------------------

#[inline]
pub unsafe fn com_vtbl(obj: *mut c_void) -> *const usize {
    *(obj as *const *const usize)
}

#[inline]
pub unsafe fn com_release(obj: *mut c_void) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(*mut c_void) -> u32 =
            core::mem::transmute(*com_vtbl(obj).add(2));
        f(obj);
    }
}

#[inline]
pub unsafe fn com_addref(obj: *mut c_void) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(*mut c_void) -> u32 =
            core::mem::transmute(*com_vtbl(obj).add(1));
        f(obj);
    }
}

pub struct ComPtr(*mut c_void);

impl ComPtr {
    pub const fn null() -> Self {
        Self(core::ptr::null_mut())
    }
    pub unsafe fn from_raw(p: *mut c_void) -> Self {
        Self(p)
    }
    pub fn as_ptr(&self) -> *mut c_void {
        self.0
    }
    pub fn is_null(&self) -> bool {
        self.0.is_null()
    }
}

impl Drop for ComPtr {
    fn drop(&mut self) {
        unsafe { com_release(self.0) };
        self.0 = core::ptr::null_mut();
    }
}

// ID2D1Factory helpers
pub unsafe fn d2d_create_hwnd_rt(
    factory: *mut c_void,
    rt_props: &D2D1_RENDER_TARGET_PROPERTIES,
    hwnd_props: &D2D1_HWND_RENDER_TARGET_PROPERTIES,
) -> Option<ComPtr> {
    let f: unsafe extern "system" fn(
        *mut c_void,
        *const D2D1_RENDER_TARGET_PROPERTIES,
        *const D2D1_HWND_RENDER_TARGET_PROPERTIES,
        *mut *mut c_void,
    ) -> HRESULT = core::mem::transmute(*com_vtbl(factory).add(14));
    let mut out: *mut c_void = core::ptr::null_mut();
    if succeeded(f(factory, rt_props, hwnd_props, &mut out)) && !out.is_null() {
        Some(ComPtr::from_raw(out))
    } else {
        None
    }
}

// ID2D1RenderTarget / ID2D1HwndRenderTarget helpers
pub unsafe fn rt_create_bitmap(
    rt: *mut c_void,
    size: D2D1_SIZE_U,
    src_data: *const u8,
    pitch: u32,
    props: &D2D1_BITMAP_PROPERTIES,
) -> Option<ComPtr> {
    let f: unsafe extern "system" fn(
        *mut c_void,
        D2D1_SIZE_U,
        LPCVOID,
        u32,
        *const D2D1_BITMAP_PROPERTIES,
        *mut *mut c_void,
    ) -> HRESULT = core::mem::transmute(*com_vtbl(rt).add(4));
    let mut out: *mut c_void = core::ptr::null_mut();
    if succeeded(f(rt, size, src_data.cast(), pitch, props, &mut out)) && !out.is_null() {
        Some(ComPtr::from_raw(out))
    } else {
        None
    }
}

pub unsafe fn rt_create_solid_brush(rt: *mut c_void, color: D2D1_COLOR_F) -> Option<ComPtr> {
    let f: unsafe extern "system" fn(
        *mut c_void,
        *const D2D1_COLOR_F,
        LPCVOID,
        *mut *mut c_void,
    ) -> HRESULT = core::mem::transmute(*com_vtbl(rt).add(8));
    let mut out: *mut c_void = core::ptr::null_mut();
    if succeeded(f(rt, &color, core::ptr::null(), &mut out)) && !out.is_null() {
        Some(ComPtr::from_raw(out))
    } else {
        None
    }
}

pub unsafe fn brush_set_color(brush: *mut c_void, color: D2D1_COLOR_F) {
    let f: unsafe extern "system" fn(*mut c_void, *const D2D1_COLOR_F) =
        core::mem::transmute(*com_vtbl(brush).add(8));
    f(brush, &color);
}

pub unsafe fn rt_create_gradient_stops(
    rt: *mut c_void,
    stops: &[D2D1_GRADIENT_STOP],
) -> Option<ComPtr> {
    let f: unsafe extern "system" fn(
        *mut c_void,
        *const D2D1_GRADIENT_STOP,
        u32,
        u32,
        u32,
        *mut *mut c_void,
    ) -> HRESULT = core::mem::transmute(*com_vtbl(rt).add(9));
    let mut out: *mut c_void = core::ptr::null_mut();
    if succeeded(f(
        rt,
        stops.as_ptr(),
        stops.len() as u32,
        D2D1_GAMMA_2_2,
        D2D1_EXTEND_MODE_CLAMP,
        &mut out,
    )) && !out.is_null()
    {
        Some(ComPtr::from_raw(out))
    } else {
        None
    }
}

pub unsafe fn rt_create_linear_gradient_brush(
    rt: *mut c_void,
    props: &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    stops: *mut c_void,
) -> Option<ComPtr> {
    let f: unsafe extern "system" fn(
        *mut c_void,
        *const D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
        LPCVOID,
        *mut c_void,
        *mut *mut c_void,
    ) -> HRESULT = core::mem::transmute(*com_vtbl(rt).add(10));
    let mut out: *mut c_void = core::ptr::null_mut();
    if succeeded(f(rt, props, core::ptr::null(), stops, &mut out)) && !out.is_null() {
        Some(ComPtr::from_raw(out))
    } else {
        None
    }
}

pub unsafe fn rt_draw_line(
    rt: *mut c_void,
    p0: D2D1_POINT_2F,
    p1: D2D1_POINT_2F,
    brush: *mut c_void,
    width: f32,
) {
    let f: unsafe extern "system" fn(
        *mut c_void,
        D2D1_POINT_2F,
        D2D1_POINT_2F,
        *mut c_void,
        f32,
        *mut c_void,
    ) = core::mem::transmute(*com_vtbl(rt).add(15));
    f(rt, p0, p1, brush, width, core::ptr::null_mut());
}

pub unsafe fn rt_fill_rect(rt: *mut c_void, rect: &D2D1_RECT_F, brush: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void, *const D2D1_RECT_F, *mut c_void) =
        core::mem::transmute(*com_vtbl(rt).add(17));
    f(rt, rect, brush);
}

pub unsafe fn rt_draw_rounded_rect(
    rt: *mut c_void,
    rr: &D2D1_ROUNDED_RECT,
    brush: *mut c_void,
    width: f32,
) {
    let f: unsafe extern "system" fn(
        *mut c_void,
        *const D2D1_ROUNDED_RECT,
        *mut c_void,
        f32,
        *mut c_void,
    ) = core::mem::transmute(*com_vtbl(rt).add(18));
    f(rt, rr, brush, width, core::ptr::null_mut());
}

pub unsafe fn rt_fill_rounded_rect(rt: *mut c_void, rr: &D2D1_ROUNDED_RECT, brush: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void, *const D2D1_ROUNDED_RECT, *mut c_void) =
        core::mem::transmute(*com_vtbl(rt).add(19));
    f(rt, rr, brush);
}

pub unsafe fn rt_fill_ellipse(rt: *mut c_void, e: &D2D1_ELLIPSE, brush: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void, *const D2D1_ELLIPSE, *mut c_void) =
        core::mem::transmute(*com_vtbl(rt).add(21));
    f(rt, e, brush);
}

pub unsafe fn rt_draw_bitmap(
    rt: *mut c_void,
    bmp: *mut c_void,
    dst: &D2D1_RECT_F,
    opacity: f32,
) {
    let f: unsafe extern "system" fn(
        *mut c_void,
        *mut c_void,
        *const D2D1_RECT_F,
        f32,
        u32,
        *const D2D1_RECT_F,
    ) = core::mem::transmute(*com_vtbl(rt).add(26));
    f(
        rt,
        bmp,
        dst,
        opacity,
        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
        core::ptr::null(),
    );
}

pub unsafe fn rt_draw_text(
    rt: *mut c_void,
    text_u16: &[u16],
    fmt: *mut c_void,
    rect: &D2D1_RECT_F,
    brush: *mut c_void,
    options: u32,
) {
    let f: unsafe extern "system" fn(
        *mut c_void,
        *const u16,
        u32,
        *mut c_void,
        *const D2D1_RECT_F,
        *mut c_void,
        u32,
        u32,
    ) = core::mem::transmute(*com_vtbl(rt).add(27));
    f(
        rt,
        text_u16.as_ptr(),
        text_u16.len() as u32,
        fmt,
        rect,
        brush,
        options,
        0, // DWRITE_MEASURING_MODE_NATURAL
    );
}

pub unsafe fn rt_set_antialias_mode(rt: *mut c_void, mode: u32) {
    let f: unsafe extern "system" fn(*mut c_void, u32) =
        core::mem::transmute(*com_vtbl(rt).add(32));
    f(rt, mode);
}

pub unsafe fn rt_set_text_antialias_mode(rt: *mut c_void, mode: u32) {
    let f: unsafe extern "system" fn(*mut c_void, u32) =
        core::mem::transmute(*com_vtbl(rt).add(34));
    f(rt, mode);
}

pub unsafe fn rt_push_clip(rt: *mut c_void, rect: &D2D1_RECT_F) {
    let f: unsafe extern "system" fn(*mut c_void, *const D2D1_RECT_F, u32) =
        core::mem::transmute(*com_vtbl(rt).add(45));
    f(rt, rect, D2D1_ANTIALIAS_MODE_ALIASED);
}

pub unsafe fn rt_pop_clip(rt: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void) = core::mem::transmute(*com_vtbl(rt).add(46));
    f(rt);
}

pub unsafe fn rt_clear(rt: *mut c_void, color: D2D1_COLOR_F) {
    let f: unsafe extern "system" fn(*mut c_void, *const D2D1_COLOR_F) =
        core::mem::transmute(*com_vtbl(rt).add(47));
    f(rt, &color);
}

pub unsafe fn rt_begin_draw(rt: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void) = core::mem::transmute(*com_vtbl(rt).add(48));
    f(rt);
}

pub unsafe fn rt_end_draw(rt: *mut c_void) -> HRESULT {
    let f: unsafe extern "system" fn(*mut c_void, *mut u64, *mut u64) -> HRESULT =
        core::mem::transmute(*com_vtbl(rt).add(49));
    f(rt, core::ptr::null_mut(), core::ptr::null_mut())
}

pub unsafe fn rt_set_dpi(rt: *mut c_void, dpi_x: f32, dpi_y: f32) {
    let f: unsafe extern "system" fn(*mut c_void, f32, f32) =
        core::mem::transmute(*com_vtbl(rt).add(51));
    f(rt, dpi_x, dpi_y);
}

pub unsafe fn rt_resize(rt: *mut c_void, size: D2D1_SIZE_U) -> HRESULT {
    let f: unsafe extern "system" fn(*mut c_void, *const D2D1_SIZE_U) -> HRESULT =
        core::mem::transmute(*com_vtbl(rt).add(58));
    f(rt, &size)
}

// IDWriteFactory & IDWriteTextFormat helpers
pub unsafe fn dwrite_create_text_format(
    dw: *mut c_void,
    family: &str,
    weight: u32,
    size: f32,
) -> Option<ComPtr> {
    let fam_w = crate::rt::to_wide_null(family);
    let loc_w = crate::rt::to_wide_null("zh-cn");
    let f: unsafe extern "system" fn(
        *mut c_void,
        LPCWSTR,
        *mut c_void,
        u32,
        u32,
        u32,
        f32,
        LPCWSTR,
        *mut *mut c_void,
    ) -> HRESULT = core::mem::transmute(*com_vtbl(dw).add(15));
    let mut out: *mut c_void = core::ptr::null_mut();
    if succeeded(f(
        dw,
        fam_w.as_ptr(),
        core::ptr::null_mut(),
        weight,
        DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_STRETCH_NORMAL,
        size,
        loc_w.as_ptr(),
        &mut out,
    )) && !out.is_null()
    {
        Some(ComPtr::from_raw(out))
    } else {
        None
    }
}

pub unsafe fn dwrite_create_ellipsis_sign(dw: *mut c_void, fmt: *mut c_void) -> Option<ComPtr> {
    let f: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT =
        core::mem::transmute(*com_vtbl(dw).add(20));
    let mut out: *mut c_void = core::ptr::null_mut();
    if succeeded(f(dw, fmt, &mut out)) && !out.is_null() {
        Some(ComPtr::from_raw(out))
    } else {
        None
    }
}

pub unsafe fn tf_set_text_alignment(fmt: *mut c_void, align: u32) {
    let f: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT =
        core::mem::transmute(*com_vtbl(fmt).add(3));
    let _ = f(fmt, align);
}

pub unsafe fn tf_set_paragraph_alignment(fmt: *mut c_void, align: u32) {
    let f: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT =
        core::mem::transmute(*com_vtbl(fmt).add(4));
    let _ = f(fmt, align);
}

pub unsafe fn tf_set_word_wrapping(fmt: *mut c_void, wrap: u32) {
    let f: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT =
        core::mem::transmute(*com_vtbl(fmt).add(5));
    let _ = f(fmt, wrap);
}

pub unsafe fn tf_set_trimming(fmt: *mut c_void, opts: &DWRITE_TRIMMING, sign: *mut c_void) {
    let f: unsafe extern "system" fn(*mut c_void, *const DWRITE_TRIMMING, *mut c_void) -> HRESULT =
        core::mem::transmute(*com_vtbl(fmt).add(9));
    let _ = f(fmt, opts, sign);
}

// IImageList::GetIcon (slot 10)
pub unsafe fn image_list_get_icon(list: *mut c_void, index: i32, flags: u32) -> HICON {
    let f: unsafe extern "system" fn(*mut c_void, i32, u32, *mut HICON) -> HRESULT =
        core::mem::transmute(*com_vtbl(list).add(10));
    let mut icon: HICON = core::ptr::null_mut();
    if succeeded(f(list, index, flags, &mut icon)) {
        icon
    } else {
        core::ptr::null_mut()
    }
}
