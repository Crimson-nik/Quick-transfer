//! True GPU-accelerated Bottle-Green Mesh Gradient + Breathing Aurora + Subtle Film Grain
//! rendered cleanly with `iced::widget::canvas::gradient::Linear` multi-pass washes
//! (zero banding, zero rings, silky smooth on every Windows & Linux GPU).

use crate::theme::Palette;
use iced::mouse;
use iced::widget::canvas::{gradient, Frame, Geometry, Program};
use iced::{Color, Point, Rectangle, Renderer, Size, Theme};
use qrcode::{Color as QrColor, QrCode};

/// Smooth Bottle-Green → lighter emerald mesh gradient with breathing aurora sheen & film grain.
#[derive(Debug, Clone, Copy)]
pub struct BottleGreenAurora {
    pub phase: f32,
    pub palette: Palette,
}

impl<Message> Program<Message> for BottleGreenAurora {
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
        let w = bounds.width;
        let h = bounds.height;
        let t = self.phase;

        // 1. Base diagonal Bottle-Green -> lighter emerald smooth gradient.
        let base_grad = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w * 0.92, h))
            .add_stop(0.0, self.palette.grad_top)
            .add_stop(0.50, self.palette.grad_mid)
            .add_stop(1.0, self.palette.grad_bottom);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), base_grad);

        // 2. Drifting top-right emerald aurora sheen (smooth linear fade to 0.0 alpha).
        let shift_x = (t * 0.35).sin() * w * 0.14;
        let sheen_a = gradient::Linear::new(
            Point::new(w * 0.85 + shift_x, 0.0),
            Point::new(w * 0.25, h * 0.72),
        )
        .add_stop(0.0, self.palette.aurora_a)
        .add_stop(
            0.55,
            Color::from_rgba(
                self.palette.aurora_a.r,
                self.palette.aurora_a.g,
                self.palette.aurora_a.b,
                self.palette.aurora_a.a * 0.25,
            ),
        )
        .add_stop(
            1.0,
            Color::from_rgba(
                self.palette.aurora_a.r,
                self.palette.aurora_a.g,
                self.palette.aurora_a.b,
                0.0,
            ),
        );
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), sheen_a);

        // 3. Breathing bottom-left mint wash (soft opposing counter-gradient for true mesh depth).
        let shift_y = (t * 0.28 + 1.1).cos() * h * 0.12;
        let sheen_b = gradient::Linear::new(
            Point::new(0.0, h + shift_y),
            Point::new(w * 0.78, h * 0.18),
        )
        .add_stop(0.0, self.palette.aurora_b)
        .add_stop(
            0.60,
            Color::from_rgba(
                self.palette.aurora_b.r,
                self.palette.aurora_b.g,
                self.palette.aurora_b.b,
                self.palette.aurora_b.a * 0.22,
            ),
        )
        .add_stop(
            1.0,
            Color::from_rgba(
                self.palette.aurora_b.r,
                self.palette.aurora_b.g,
                self.palette.aurora_b.b,
                0.0,
            ),
        );
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), sheen_b);

        // 4. Subtle top highlight veil giving frosted-glass depth across the top edge.
        let top_veil = gradient::Linear::new(Point::new(w * 0.5, 0.0), Point::new(w * 0.5, h * 0.45))
            .add_stop(0.0, self.palette.aurora_c)
            .add_stop(
                1.0,
                Color::from_rgba(
                    self.palette.aurora_c.r,
                    self.palette.aurora_c.g,
                    self.palette.aurora_c.b,
                    0.0,
                ),
            );
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), top_veil);

        // 5. Ultra-subtle procedural film-grain stipple preventing banding & adding tactile luxury.
        let step = 42.0f32;
        let cols = (w / step).ceil() as u32;
        let rows = (h / step).ceil() as u32;
        for r in 0..rows {
            for c in 0..cols {
                let hash = ((r.wrapping_mul(73_856_093)) ^ (c.wrapping_mul(19_349_663))) & 0xFF;
                if hash < 110 {
                    let jx = ((hash * 13) % 37) as f32;
                    let jy = ((hash * 29) % 37) as f32;
                    frame.fill_rectangle(
                        Point::new(c as f32 * step + jx, r as f32 * step + jy),
                        Size::new(1.5, 1.5),
                        self.palette.grain_color,
                    );
                }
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

        let dark = Color::from_rgb8(5, 31, 24);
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
