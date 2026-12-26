//! Minimal, crisp GPU background canvas (subtle linear gradient + faint dot grid)
//! and native scannable QR code renderer.

use crate::theme::Palette;
use iced::mouse;
use iced::widget::canvas::{Frame, Geometry, Path, Program};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};
use qrcode::{Color as QrColor, QrCode};

/// Ultra-clean studio background: soft top-to-bottom tint + whisper-faint dot grid.
#[derive(Debug, Clone, Copy)]
pub struct CleanBackground {
    pub palette: Palette,
}

impl<Message> Program<Message> for CleanBackground {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), self.palette.bg_base);

        // Whisper-faint dot grid (Linear / Raycast aesthetic — zero visual clutter).
        let spacing = 28.0f32;
        let dot_radius = 1.0f32;
        let cols = (bounds.width / spacing).ceil() as i32;
        let rows = (bounds.height / spacing).ceil() as i32;
        for r in 0..=rows {
            for c in 0..=cols {
                let pt = Point::new(c as f32 * spacing + 14.0, r as f32 * spacing + 14.0);
                let dot = Path::circle(pt, dot_radius);
                frame.fill(&dot, self.palette.dot_color);
            }
        }

        vec![frame.into_geometry()]
    }
}

/// Renders a crisp scannable QR code natively on `iced::widget::canvas` with quiet zone.
#[derive(Debug, Clone)]
pub struct QrCanvas {
    pub payload: String,
}

impl<Message> Program<Message> for QrCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), Color::WHITE);

        let Ok(code) = QrCode::new(self.payload.as_bytes()) else {
            return vec![frame.into_geometry()];
        };
        let width = code.width();
        let quiet = 4usize;
        let total_modules = (width + quiet * 2) as f32;
        let side = bounds.width.min(bounds.height);
        let module_px = side / total_modules;
        let offset_x = (bounds.width - side) * 0.5;
        let offset_y = (bounds.height - side) * 0.5;

        let dark = Color::from_rgb8(12, 18, 28);
        for y in 0..width {
            for x in 0..width {
                if code[(x, y)] == QrColor::Dark {
                    let px = offset_x + (x + quiet) as f32 * module_px;
                    let py = offset_y + (y + quiet) as f32 * module_px;
                    frame.fill_rectangle(
                        Point::new(px, py),
                        Size::new(module_px + 0.35, module_px + 0.35),
                        dark,
                    );
                }
            }
        }

        vec![frame.into_geometry()]
    }
}
