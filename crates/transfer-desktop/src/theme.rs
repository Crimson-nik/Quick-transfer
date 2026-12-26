//! Bottle-Green Frosted-Glass design system for QuickTransfer Desktop.
//!
//! Dark Mode: Signature deep bottle green -> lighter emerald glassmorphism.
//! Light Mode: Airy misty sage -> cool jade glass with deep forest ink contrast.

use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

/// Complete light/dark semantic color palette with guaranteed contrast.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub grad_top: Color,
    pub grad_mid: Color,
    pub grad_bottom: Color,
    pub aurora_a: Color,
    pub aurora_b: Color,
    pub aurora_c: Color,
    pub grain_color: Color,
    pub glass_sidebar: Color,
    pub glass_surface: Color,
    pub glass_elevated: Color,
    pub glass_bubble_self: Color,
    pub glass_bubble_peer: Color,
    pub hairline: Color,
    pub hairline_strong: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_on_accent: Color,
    pub accent: Color,
    pub accent_hover: Color,
    pub accent_soft: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    pub scrim: Color,
    pub shadow_color: Color,
}

impl Palette {
    /// Signature Bottle Green dark glass palette.
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            grad_top: Color::from_rgb8(5, 31, 24),       // #051F18 deep bottle green
            grad_mid: Color::from_rgb8(10, 54, 42),      // #0A362A rich bottle green
            grad_bottom: Color::from_rgb8(20, 89, 68),   // #145944 lighter emerald
            aurora_a: Color::from_rgba8(52, 211, 153, 0.22),
            aurora_b: Color::from_rgba8(16, 185, 129, 0.18),
            aurora_c: Color::from_rgba8(110, 231, 183, 0.13),
            grain_color: Color::from_rgba8(236, 253, 245, 0.025),
            glass_sidebar: Color::from_rgba8(6, 32, 25, 0.62),
            glass_surface: Color::from_rgba8(11, 46, 36, 0.56),
            glass_elevated: Color::from_rgba8(19, 68, 53, 0.68),
            glass_bubble_self: Color::from_rgba8(16, 122, 92, 0.78),
            glass_bubble_peer: Color::from_rgba8(13, 52, 41, 0.70),
            hairline: Color::from_rgba8(167, 243, 208, 0.17),
            hairline_strong: Color::from_rgba8(110, 231, 183, 0.34),
            text_primary: Color::from_rgb8(236, 253, 245),   // #ECFDF5 crisp ivory-mint
            text_secondary: Color::from_rgb8(186, 232, 214),
            text_muted: Color::from_rgb8(142, 191, 174),
            text_on_accent: Color::from_rgb8(4, 24, 18),
            accent: Color::from_rgb8(52, 211, 153),          // #34D399 bright emerald
            accent_hover: Color::from_rgb8(110, 231, 183),   // #6EE7B7 mint glow
            accent_soft: Color::from_rgba8(52, 211, 153, 0.16),
            success: Color::from_rgb8(52, 211, 153),
            warning: Color::from_rgb8(251, 191, 36),
            danger: Color::from_rgb8(248, 113, 113),
            scrim: Color::from_rgba8(3, 18, 14, 0.62),
            shadow_color: Color::from_rgba8(0, 10, 7, 0.36),
        }
    }

    /// Misty sage frosted-glass light palette with crisp deep forest ink.
    pub fn light() -> Self {
        Self {
            is_dark: false,
            grad_top: Color::from_rgb8(234, 244, 240),    // #EAF4F0 misty sage
            grad_mid: Color::from_rgb8(243, 249, 246),    // #F3F9F6 airy mint-white
            grad_bottom: Color::from_rgb8(208, 233, 223), // #D0E9DF cool jade wash
            aurora_a: Color::from_rgba8(52, 211, 153, 0.24),
            aurora_b: Color::from_rgba8(13, 148, 110, 0.16),
            aurora_c: Color::from_rgba8(167, 243, 208, 0.30),
            grain_color: Color::from_rgba8(6, 40, 30, 0.02),
            glass_sidebar: Color::from_rgba8(255, 255, 255, 0.62),
            glass_surface: Color::from_rgba8(255, 255, 255, 0.66),
            glass_elevated: Color::from_rgba8(255, 255, 255, 0.84),
            glass_bubble_self: Color::from_rgba8(13, 110, 82, 0.90),
            glass_bubble_peer: Color::from_rgba8(255, 255, 255, 0.80),
            hairline: Color::from_rgba8(10, 62, 47, 0.13),
            hairline_strong: Color::from_rgba8(13, 110, 82, 0.32),
            text_primary: Color::from_rgb8(6, 40, 30),    // #06281E deep forest ink
            text_secondary: Color::from_rgb8(36, 80, 66),
            text_muted: Color::from_rgb8(76, 117, 103),
            text_on_accent: Color::WHITE,
            accent: Color::from_rgb8(13, 110, 82),        // #0D6E52 rich bottle green
            accent_hover: Color::from_rgb8(16, 138, 103),
            accent_soft: Color::from_rgba8(13, 110, 82, 0.11),
            success: Color::from_rgb8(5, 122, 85),
            warning: Color::from_rgb8(180, 83, 9),
            danger: Color::from_rgb8(210, 42, 42),
            scrim: Color::from_rgba8(6, 36, 27, 0.35),
            shadow_color: Color::from_rgba8(6, 40, 30, 0.10),
        }
    }

    pub fn from_dark(is_dark: bool) -> Self {
        if is_dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    /// Real `iced::Theme` so native scrollbars/progress bars match the Bottle-Green mood.
    pub fn to_iced_theme(self) -> Theme {
        Theme::custom(
            if self.is_dark {
                "Bottle Green Dark".to_owned()
            } else {
                "Misty Sage Light".to_owned()
            },
            iced::theme::Palette {
                background: self.grad_top,
                text: self.text_primary,
                primary: self.accent,
                success: self.success,
                danger: self.danger,
            },
        )
    }
}

pub fn frosted_sidebar(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.glass_sidebar)),
        border: Border {
            color: p.hairline,
            width: 1.0,
            radius: 0.0.into(),
        },
        shadow: Shadow {
            color: p.shadow_color,
            offset: Vector::new(4.0, 0.0),
            blur_radius: 24.0,
        },
        text_color: Some(p.text_primary),
    }
}

pub fn frosted_card(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.glass_surface)),
        border: Border {
            color: p.hairline,
            width: 1.0,
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: p.shadow_color,
            offset: Vector::new(0.0, 8.0),
            blur_radius: 26.0,
        },
        text_color: Some(p.text_primary),
    }
}

pub fn frosted_bento(p: Palette, highlight: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if highlight {
            p.glass_elevated
        } else {
            p.glass_surface
        })),
        border: Border {
            color: if highlight {
                p.hairline_strong
            } else {
                p.hairline
            },
            width: 1.0,
            radius: 18.0.into(),
        },
        shadow: Shadow {
            color: p.shadow_color,
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        text_color: Some(p.text_primary),
    }
}

pub fn frosted_bubble(p: Palette, is_self: bool, pinned: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if is_self {
            p.glass_bubble_self
        } else {
            p.glass_bubble_peer
        })),
        border: Border {
            color: if pinned {
                p.accent
            } else if is_self {
                Color::from_rgba8(167, 243, 208, 0.28)
            } else {
                p.hairline
            },
            width: if pinned { 1.5 } else { 1.0 },
            radius: 16.0.into(),
        },
        shadow: Shadow {
            color: p.shadow_color,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
        text_color: Some(if is_self {
            Color::WHITE
        } else {
            p.text_primary
        }),
    }
}

pub fn toast_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.glass_elevated)),
        border: Border {
            color: p.hairline_strong,
            width: 1.0,
            radius: 999.0.into(),
        },
        shadow: Shadow {
            color: p.shadow_color,
            offset: Vector::new(0.0, 10.0),
            blur_radius: 28.0,
        },
        text_color: Some(p.text_primary),
    }
}

pub fn scrim_overlay(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.scrim)),
        border: Border::default(),
        shadow: Shadow::default(),
        text_color: Some(p.text_primary),
    }
}

pub fn drop_card_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.glass_elevated)),
        border: Border {
            color: p.accent,
            width: 2.0,
            radius: 22.0.into(),
        },
        shadow: Shadow {
            color: Color::from_rgba(p.accent.r, p.accent.g, p.accent.b, 0.28),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 36.0,
        },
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

/// Primary button with subtle hover glow & tactile press feel.
pub fn primary_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, y_off, blur) = match status {
            button::Status::Hovered => (p.accent_hover, -1.5, 18.0),
            button::Status::Pressed => (p.accent, 1.0, 6.0),
            _ => (p.accent, 0.0, 12.0),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_on_accent,
            border: Border {
                color: Color::from_rgba8(236, 253, 245, if p.is_dark { 0.22 } else { 0.0 }),
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow {
                color: Color::from_rgba(p.accent.r, p.accent.g, p.accent.b, 0.30),
                offset: Vector::new(0.0, 4.0 + y_off),
                blur_radius: blur,
            },
        }
    }
}

/// Glass sidebar / tab button with hover lift & crisp active emerald highlight.
pub fn nav_button(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            p.accent_soft
        } else {
            match status {
                button::Status::Hovered => p.glass_elevated,
                button::Status::Pressed => p.accent_soft,
                _ => Color::TRANSPARENT,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.accent } else { p.text_secondary },
            border: Border {
                color: if active {
                    p.hairline_strong
                } else if status == button::Status::Hovered {
                    p.hairline
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 10.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

/// Frosted micro-action chip button (Open / Show / Save a Copy / Pin / Copy OTP).
pub fn chip_button(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            p.accent_soft
        } else {
            match status {
                button::Status::Hovered => p.accent_soft,
                button::Status::Pressed => p.glass_elevated,
                _ => p.glass_elevated,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if active { p.accent } else { p.text_primary },
            border: Border {
                color: if active {
                    p.accent
                } else if status == button::Status::Hovered {
                    p.hairline_strong
                } else {
                    p.hairline
                },
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
        }
    }
}

pub fn frosted_input(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused => p.accent,
            text_input::Status::Hovered => p.hairline_strong,
            _ => p.hairline,
        };
        text_input::Style {
            background: Background::Color(p.glass_elevated),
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
