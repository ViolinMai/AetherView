mod app;
mod icons;
mod server;
mod theme;
mod ui;
mod widgets;

use aether_core::AppConfig;
use aether_platform::configure_wayland_and_vulkan;
use app::AetherApp;
use iced::Size;

fn load_system_fonts() -> (Vec<Vec<u8>>, bool) {
    let sf_candidates = [
        "/home/march/.local/share/fonts/SF-Pro/SFPRODISPLAYREGULAR.OTF",
        "/home/march/.local/share/fonts/SF-Pro/SFPRODISPLAYMEDIUM.OTF",
        "/home/march/.local/share/fonts/SF-Pro/SFPRODISPLAYBOLD.OTF",
        "/home/march/.local/share/fonts/SF-Pro/SFPRODISPLAYSEMIBOLDITALIC.OTF",
        "/home/march/.local/share/fonts/SF-Pro/SFPRODISPLAYHEAVYITALIC.OTF",
        "/home/march/.local/share/fonts/SF-Pro/SF-Arabic.ttf",
    ];
    let fallback_candidates = [
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Medium.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/noto/NotoSansArabic-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansArabic-Medium.ttf",
        "/usr/share/fonts/noto/NotoSansArabic-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ];
    let mut loaded = Vec::new();
    let mut has_sf = false;
    for path in sf_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            if path.contains("SFPRODISPLAYREGULAR") {
                has_sf = true;
            }
            loaded.push(bytes);
        }
    }
    for path in fallback_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            loaded.push(bytes);
        }
    }
    (loaded, has_sf)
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

    // Headless LAN Manga Server mode: `aetherview --serve [--port <N>]`
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--serve") {
        let mut port = config.manga_server_port;
        if let Some(pos) = args.iter().position(|a| a == "--port") {
            if let Some(p_val) = args.get(pos + 1).and_then(|s| s.parse::<u16>().ok()) {
                port = p_val;
            }
        }
        server::run_headless_server(port);
        return Ok(());
    }

    configure_wayland_and_vulkan(config.gpu_backend);

    let (fonts, has_sf) = load_system_fonts();

    let mut app = iced::application(AetherApp::title, AetherApp::update, AetherApp::view)
        .subscription(AetherApp::subscription)
        .theme(AetherApp::theme)
        .window(iced::window::Settings {
            size: Size::new(config.window_width as f32, config.window_height as f32),
            min_size: Some(Size::new(420.0, 320.0)),
            ..Default::default()
        })
        .antialiasing(false);

    if has_sf {
        app = app.default_font(theme::font_set_for(config.font_style).regular);
    }

    for font_bytes in fonts {
        app = app.font(font_bytes);
    }

    app.run_with(AetherApp::boot)
}
