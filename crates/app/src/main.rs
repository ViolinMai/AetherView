mod app;
mod icons;
mod theme;
mod ui;
mod widgets;

use aether_core::AppConfig;
use aether_platform::configure_wayland_and_vulkan;
use app::AetherApp;
use iced::Size;

fn load_system_arabic_fonts() -> Vec<Vec<u8>> {
    let candidates = [
        "/usr/share/fonts/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansArabic-Medium.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ];
    let mut loaded = Vec::new();
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            loaded.push(bytes);
        }
    }
    loaded
}

pub fn main() -> iced::Result {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                tracing_subscriber::EnvFilter::new("warn,fontdb=error,wgpu_hal=error,aetherview=info")
            }),
        )
        .init();

    let config = AppConfig::load();
    configure_wayland_and_vulkan(config.gpu_backend);

    let mut app = iced::application(AetherApp::title, AetherApp::update, AetherApp::view)
        .subscription(AetherApp::subscription)
        .theme(AetherApp::theme)
        .window(iced::window::Settings {
            size: Size::new(config.window_width as f32, config.window_height as f32),
            min_size: Some(Size::new(420.0, 320.0)),
            ..Default::default()
        })
        .antialiasing(false);

    for font_bytes in load_system_arabic_fonts() {
        app = app.font(font_bytes);
    }

    app.run_with(AetherApp::boot)
}
