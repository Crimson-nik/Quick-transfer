//! QuickTransfer Desktop entry point (100% pure Rust `iced` + `wgpu`).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ambient;
mod app;
mod platform;
mod theme;

use app::QuickTransferApp;
use iced::Size;

fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    iced::application(
        QuickTransferApp::title,
        QuickTransferApp::update,
        QuickTransferApp::view,
    )
    .subscription(QuickTransferApp::subscription)
    .theme(QuickTransferApp::theme)
    .window_size(Size::new(1120.0, 740.0))
    .antialiasing(true)
    .run_with(QuickTransferApp::boot)
}
