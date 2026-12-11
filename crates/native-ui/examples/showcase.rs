//! Runnable Clean Native Windows 11 GPUI showcase:
//!   cargo run -p native-ui --features gpui --example showcase

#[cfg(target_os = "windows")]
fn main() {
    use gpui::{App, WindowBackgroundAppearance, WindowOptions, prelude::*};
    use native_ui::gpui_kit::showcase::ShowcaseView;

    gpui_platform::application().run(|cx: &mut App| {
        let options = WindowOptions {
            window_background: WindowBackgroundAppearance::MicaAltBackdrop,
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            cx.new(|cx| ShowcaseView::new(window, cx))
        })
        .detach();
    });
}

#[cfg(not(target_os = "windows"))]
fn main() {
    eprintln!("native-ui showcase targets Windows 11 GPUI (Direct3D 11 + Mica Alt).");
}
