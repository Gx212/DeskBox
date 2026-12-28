#![allow(dead_code)]
//! Windows 11 dark translucent minimalist frosted-glass design tokens.

#[derive(Clone, Copy)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    pub const fn hex(rgb: u32, a: f32) -> Self {
        Self {
            r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
            g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
            b: (rgb & 0xFF) as f32 / 255.0,
            a,
        }
    }
}

/// DWM Acrylic tint (AABBGGRR format).
/// Deep smoky obsidian (#111419) at ~46% alpha lets the live blurred wallpaper shine through
/// while keeping white typography crisp and effortless to read.
pub const ACRYLIC_TINT_ABGR: u32 = 0x76_191411;
/// Slightly stronger tint while dragging a box for crisp depth perception.
pub const ACRYLIC_TINT_DRAG_ABGR: u32 = 0x94_1D1714;
/// Stronger tint when the box is highlighted as a drop target.
pub const ACRYLIC_TINT_DROP_ABGR: u32 = 0x8E_2A1E16;

/// Subtle interior dark veil rendered in Direct2D for rich multi-layer glass depth.
pub const GLASS_VEIL: Rgba = Rgba::hex(0x0E1116, 0.28);
pub const GLASS_VEIL_HOVER: Rgba = Rgba::hex(0x12161D, 0.34);

/// Header bar tint & hairline divider.
pub const HEADER_BG: Rgba = Rgba::hex(0xFFFFFF, 0.035);
pub const HEADER_BG_HOVER: Rgba = Rgba::hex(0xFFFFFF, 0.065);
pub const HEADER_DIVIDER: Rgba = Rgba::hex(0xFFFFFF, 0.075);

/// Crisp specular hairline borders (Win11 frosted glass signature).
pub const BORDER_OUTER: Rgba = Rgba::hex(0xFFFFFF, 0.13);
pub const BORDER_TOP_SPECULAR: Rgba = Rgba::hex(0xFFFFFF, 0.24);
pub const BORDER_ACTIVE: Rgba = Rgba::hex(0xFFFFFF, 0.26);
pub const BORDER_DROP_TARGET: Rgba = Rgba::hex(0x60CDFF, 0.85);
pub const DROP_TARGET_WASH: Rgba = Rgba::hex(0x60CDFF, 0.10);

/// Subtle accent (Windows 11 Fluent Sky Blue).
pub const ACCENT: Rgba = Rgba::hex(0x60CDFF, 0.92);
pub const ACCENT_SOFT: Rgba = Rgba::hex(0x60CDFF, 0.22);

/// Typography colors.
pub const TEXT_TITLE: Rgba = Rgba::hex(0xF5F7FA, 0.96);
pub const TEXT_COUNT: Rgba = Rgba::hex(0xD8E0EB, 0.62);
pub const TEXT_ITEM: Rgba = Rgba::hex(0xEEF2F7, 0.92);
pub const TEXT_META: Rgba = Rgba::hex(0xB8C4D4, 0.54);
pub const TEXT_MUTED: Rgba = Rgba::hex(0xC8D1DC, 0.45);

/// Item & UI control states.
pub const ITEM_HOVER_BG: Rgba = Rgba::hex(0xFFFFFF, 0.095);
pub const ITEM_HOVER_BORDER: Rgba = Rgba::hex(0xFFFFFF, 0.12);
pub const ITEM_SELECT_BG: Rgba = Rgba::hex(0x60CDFF, 0.20);
pub const ITEM_SELECT_BORDER: Rgba = Rgba::hex(0x60CDFF, 0.55);
pub const COUNT_PILL_BG: Rgba = Rgba::hex(0xFFFFFF, 0.09);
pub const CHEVRON_COLOR: Rgba = Rgba::hex(0xE8EEF5, 0.72);
pub const CHEVRON_HOVER_BG: Rgba = Rgba::hex(0xFFFFFF, 0.12);
pub const SCROLLBAR_THUMB: Rgba = Rgba::hex(0xFFFFFF, 0.30);

/// Inline rename box.
pub const EDIT_BG: Rgba = Rgba::hex(0x0B0E13, 0.72);
pub const EDIT_BORDER: Rgba = Rgba::hex(0x60CDFF, 0.75);

/// Logical pixel geometry metrics (scaled dynamically by monitor DPI).
pub const BOX_CORNER_RADIUS: f32 = 12.0;
pub const HEADER_HEIGHT: f32 = 38.0;
pub const CONTENT_PAD_X: f32 = 10.0;
pub const CONTENT_PAD_TOP: f32 = 8.0;
pub const CONTENT_PAD_BOTTOM: f32 = 10.0;
pub const EMPTY_BODY_HEIGHT: f32 = 44.0;
pub const MIN_BOX_WIDTH: f32 = 220.0;
pub const MIN_BOX_HEIGHT: f32 = 84.0;

/// Icon grid view metrics.
pub const CELL_WIDTH: f32 = 90.0;
pub const CELL_HEIGHT: f32 = 94.0;
pub const ICON_SIZE: f32 = 40.0;
pub const ICON_TOP_PAD: f32 = 8.0;
pub const LABEL_TOP_GAP: f32 = 6.0;
pub const ITEM_CORNER_RADIUS: f32 = 8.0;

/// Compact list view metrics.
pub const LIST_ROW_HEIGHT: f32 = 30.0;
pub const LIST_ICON_SIZE: f32 = 18.0;
pub const LIST_PAD_Y: f32 = 6.0;

pub const EDGE_MARGIN: i32 = 18;
pub const BOX_GAP: i32 = 12;

/// Animation constants (zero-CPU timer runs strictly while animating at vsync-friendly 60 Hz).
pub const ANIM_FRAME_MS: u32 = 16;
pub const ANIM_SPEED_COLLAPSE: f32 = 16.0;
pub const ANIM_SPEED_SCROLL: f32 = 18.0;
pub const ANIM_SPEED_FADE: f32 = 14.0;
pub const WHEEL_STEP: f32 = 68.0;

/// Subtle category accent dots (minimalist 6px status indicator in header).
pub const DOT_APPS: Rgba = Rgba::hex(0x60CDFF, 0.92);
pub const DOT_DOWNLOADS: Rgba = Rgba::hex(0x38D9C0, 0.92);
pub const DOT_DOCS: Rgba = Rgba::hex(0x7AD9A3, 0.92);
pub const DOT_MEDIA: Rgba = Rgba::hex(0xC69AFF, 0.92);
pub const DOT_FOLDERS: Rgba = Rgba::hex(0xF6C177, 0.92);
pub const DOT_TEMP: Rgba = Rgba::hex(0x9BA7B8, 0.85);
pub const DOT_CUSTOM: Rgba = Rgba::hex(0xF28FAD, 0.90);
