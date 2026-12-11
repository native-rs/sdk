//! Runnable Clean Native Windows 11 GPUI showcase:
//!   cargo run -p native-ui --features gpui --example showcase

#[cfg(target_os = "windows")]
fn main() {
    use gpui::{App, WindowOptions, prelude::*};
    use native_ui::gpui_kit::showcase::ShowcaseView;

    gpui_platform::application().run(|cx: &mut App| {
        cx.open_window(WindowOptions::default(), |_, cx| {
            cx.new(|_| ShowcaseView::new())
        })
        .detach();
    });
}

#[cfg(not(target_os = "windows"))]
fn main() {
    let _ = native_ui::gpui_kit::showcase::ShowcaseView::new();
    eprintln!("native-ui showcase targets Windows 11 GPUI (Direct3D 11 + Mica Alt).");
}
