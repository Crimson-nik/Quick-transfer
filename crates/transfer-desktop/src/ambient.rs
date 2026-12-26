//! GPU-accelerated ambient background canvas and crisp native QR code renderer.

use crate::theme::Palette;
use iced::mouse;
use iced::widget::canvas::{Frame, Geometry, Path, Program};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};
use qrcode::{Color as QrColor, QrCode};

/// Gently drifting translucent radial glow orbs behind the chat workspace.
#[derive(Debug, Clone, Copy)]
pub struct AmbientBackground {
    pub phase: f32,
    pub palette: Palette,
}

impl<Message> Program<Message> for AmbientBackground {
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

        let w = bounds.width;
        let h = bounds.height;
        let t = self.phase;

        let orbs = [
            (
                w * (0.22 + 0.08 * t.sin()),
                h * (0.25 + 0.07 * (t * 0.7).cos()),
                (w.min(h) * 0.42).max(160.0),
                self.palette.orb_a,
            ),
            (
                w * (0.78 + 0.09 * (t * 0.6).cos()),
                h * (0.62 + 0.08 * (t * 0.9).sin()),
                (w.min(h) * 0.48).max(190.0),
                self.palette.orb_b,
            ),
            (
                w * (0.52 + 0.07 * (t * 0.8 + 1.2).sin()),
                h * (0.85 + 0.05 * (t * 0.5).cos()),
                (w.min(h) * 0.34).max(140.0),
                self.palette.orb_c,
            ),
        ];

        // Layer concentric soft rings for a smooth GPU-friendly glow falloff.
        for (cx, cy, radius, base_color) in orbs {
            let steps = 5u8;
            for s in (1..=steps).rev() {
                let frac = s as f32 / steps as f32;
                let alpha = base_color.a * (1.0 - frac * 0.65);
                let ring = Path::circle(Point::new(cx, cy), radius * frac);
                frame.fill(
                    &ring,
                    Color::from_rgba(base_color.r, base_color.g, base_color.b, alpha),
                );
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
