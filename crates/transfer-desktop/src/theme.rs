//! Visual design tokens and crisp hairline component styles for QuickTransfer Desktop.

use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Shadow, Theme};

/// Complete light/dark semantic color palette.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub bg_base: Color,
    pub bg_sidebar: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub bg_bubble_self: Color,
    pub bg_bubble_peer: Color,
    pub border: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub orb_a: Color,
    pub orb_b: Color,
    pub orb_c: Color,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg_base: Color::from_rgb8(11, 14, 21),
            bg_sidebar: Color::from_rgb8(16, 20, 30),
            bg_surface: Color::from_rgba8(22, 27, 40, 0.88),
            bg_elevated: Color::from_rgba8(30, 37, 54, 0.94),
            bg_bubble_self: Color::from_rgb8(24, 92, 118),
            bg_bubble_peer: Color::from_rgba8(32, 39, 57, 0.95),
            border: Color::from_rgba8(148, 163, 184, 0.16),
            text_primary: Color::from_rgb8(241, 245, 249),
            text_muted: Color::from_rgb8(148, 163, 184),
            accent: Color::from_rgb8(45, 212, 191),
            accent_hover: Color::from_rgb8(94, 234, 212),
            accent_soft: Color::from_rgba8(45, 212, 191, 0.14),
            success: Color::from_rgb8(52, 211, 153),
            warning: Color::from_rgb8(251, 191, 36),
            danger: Color::from_rgb8(248, 113, 113),
            orb_a: Color::from_rgba8(45, 212, 191, 0.085),
            orb_b: Color::from_rgba8(99, 102, 241, 0.095),
            orb_c: Color::from_rgba8(56, 189, 248, 0.065),
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg_base: Color::from_rgb8(244, 247, 251),
            bg_sidebar: Color::from_rgb8(255, 255, 255),
            bg_surface: Color::from_rgba8(255, 255, 255, 0.92),
            bg_elevated: Color::from_rgb8(241, 245, 249),
            bg_bubble_self: Color::from_rgb8(15, 118, 110),
            bg_bubble_peer: Color::from_rgb8(255, 255, 255),
            border: Color::from_rgba8(15, 23, 42, 0.10),
            text_primary: Color::from_rgb8(15, 23, 42),
            text_muted: Color::from_rgb8(100, 116, 139),
            accent: Color::from_rgb8(13, 148, 136),
            accent_hover: Color::from_rgb8(15, 118, 110),
            accent_soft: Color::from_rgba8(13, 148, 136, 0.11),
            success: Color::from_rgb8(16, 185, 129),
            warning: Color::from_rgb8(217, 119, 6),
            danger: Color::from_rgb8(220, 38, 38),
            orb_a: Color::from_rgba8(45, 212, 191, 0.10),
            orb_b: Color::from_rgba8(99, 102, 241, 0.08),
            orb_c: Color::from_rgba8(56, 189, 248, 0.09),
        }
    }

    pub fn from_dark(is_dark: bool) -> Self {
        if is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn sidebar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_sidebar)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

pub fn card_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.bg_surface)),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

pub fn bubble_style(p: Palette, is_self: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if is_self {
            p.bg_bubble_self
        } else {
            p.bg_bubble_peer
        })),
        border: Border {
            color: if is_self {
                Color::TRANSPARENT
            } else {
                p.border
            },
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(if is_self {
            Color::WHITE
        } else {
            p.text_primary
        }),
    }
}

pub fn drop_overlay_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(
            p.accent.r, p.accent.g, p.accent.b, 0.14,
        ))),
        border: Border {
            color: p.accent,
            width: 2.0,
            radius: 16.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

pub fn badge_style(bg: Color, text_color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 999.0.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(text_color),
    }
}

pub fn primary_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.accent_hover,
            _ => p.accent,
        };
        let text = if p.is_dark {
            Color::from_rgb8(9, 14, 20)
        } else {
            Color::WHITE
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn subtle_button(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            p.accent_soft
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => p.bg_elevated,
                _ => Color::TRANSPARENT,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.accent } else { p.text_primary },
            border: Border {
                color: if active { p.accent } else { p.border },
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn chip_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => p.accent_soft,
            _ => p.bg_elevated,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: p.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused => p.accent,
            _ => p.border,
        };
        text_input::Style {
            background: Background::Color(p.bg_elevated),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 10.0.into(),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text_primary,
            selection: p.accent_soft,
        }
    }
}
