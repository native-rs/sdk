//! Clean native GPUI primitives backed by `native-ui` v2 tokens.
//!
//! Enable the `gpui` feature on `native-ui` in desktop apps (`Clip`, `Path`, `Run`, `Ctrl`,
//! `Shift`, `Srez`, `Hub`) to render directly with GPUI using the shared light/dark theme.

use crate::{Button, ColorScheme, Interaction, Rgb, Theme};
use gpui::{Div, Rgba, SharedString, div, prelude::*, px, rgb, rgba};

/// Converts a `native-ui` `Rgb` token into an opaque GPUI `Rgba`.
#[inline]
pub fn gpui_rgb(color: Rgb) -> Rgba {
    rgb(color.hex())
}

/// Converts a `native-ui` `Rgb` token with an 8-bit alpha into a GPUI `Rgba`.
#[inline]
pub fn gpui_rgba(color: Rgb, alpha: u8) -> Rgba {
    rgba(color.rgba_u32(alpha))
}

/// Shared clean native GPUI theme state registered via `cx.set_global(NativeTheme::new(...))`.
#[derive(Clone, Copy, Debug)]
pub struct NativeTheme {
    pub scheme: ColorScheme,
    pub tokens: Theme,
}

impl gpui::Global for NativeTheme {}

impl NativeTheme {
    pub const fn new(scheme: ColorScheme) -> Self {
        Self {
            scheme,
            tokens: Theme::for_scheme(scheme),
        }
    }

    /// Clean native root window container.
    pub fn window_surface(&self) -> Div {
        div()
            .size_full()
            .bg(gpui_rgb(self.tokens.colors.canvas))
            .text_color(gpui_rgb(self.tokens.colors.ink))
            .font_family(self.tokens.typography.family)
            .text_size(px(f32::from(self.tokens.typography.body_size)))
    }

    /// Clean native raised popup/palette card (e.g. `Run`, `Clip`, `Ctrl`).
    pub fn popup_surface(&self) -> Div {
        div()
            .bg(gpui_rgb(self.tokens.colors.raised))
            .border_1()
            .border_color(gpui_rgb(self.tokens.colors.edge))
            .rounded(px(f32::from(self.tokens.metrics.popup_radius)))
    }

    /// Clean native button styled strictly from `native-ui` tokens.
    pub fn button(&self, role: Button, state: Interaction, label: impl Into<SharedString>) -> Div {
        let style = self.tokens.button(role, state);
        let mut el = div()
            .h(px(f32::from(self.tokens.metrics.button_height)))
            .px(px(f32::from(self.tokens.metrics.gap_md)))
            .rounded(px(f32::from(self.tokens.metrics.control_radius)))
            .bg(gpui_rgb(style.fill))
            .text_color(gpui_rgb(style.text))
            .flex()
            .items_center()
            .justify_center()
            .child(label.into());
        if let Some(focus) = style.focus {
            el = el.border_2().border_color(gpui_rgb(focus));
        } else if let Some(border) = style.border {
            el = el.border_1().border_color(gpui_rgb(border));
        }
        el
    }

    /// Clean native list row for `Path`, `Clip`, `Run`, and menus.
    pub fn list_row(&self, state: Interaction) -> Div {
        let style = self.tokens.row(state);
        let mut el = div()
            .h(px(f32::from(self.tokens.metrics.row_height)))
            .px(px(f32::from(self.tokens.metrics.gap_sm)))
            .rounded(px(f32::from(self.tokens.metrics.control_radius)))
            .bg(gpui_rgb(style.fill))
            .text_color(gpui_rgb(style.text))
            .flex()
            .items_center()
            .gap(px(f32::from(self.tokens.metrics.gap_sm)));
        if let Some(focus) = style.focus {
            el = el.border_2().border_color(gpui_rgb(focus));
        }
        el
    }
}
