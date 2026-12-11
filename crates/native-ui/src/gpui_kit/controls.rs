//! Interactive Clean Native GPUI controls: buttons, inputs, toggles, badges, shortcut chips.

use super::{NativeTheme, gpui_rgb};
use crate::{Button, Interaction};
use gpui::{Div, SharedString, div, prelude::*, px};

impl NativeTheme {
    /// Clean Native button styled strictly from `native-ui` tokens (including 2px focus ring).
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

    /// Square compact icon button for toolbars and overlays (e.g. `Srez` toolbar).
    pub fn icon_button(&self, state: Interaction, glyph: impl Into<SharedString>) -> Div {
        let style = self.tokens.button(Button::Quiet, state);
        let size = f32::from(self.tokens.metrics.compact_height);
        let mut el = div()
            .w(px(size))
            .h(px(size))
            .rounded(px(f32::from(self.tokens.metrics.control_radius)))
            .bg(gpui_rgb(style.fill))
            .text_color(gpui_rgb(style.text))
            .flex()
            .items_center()
            .justify_center()
            .child(glyph.into());
        if let Some(focus) = style.focus {
            el = el.border_2().border_color(gpui_rgb(focus));
        } else if let Some(border) = style.border {
            el = el.border_1().border_color(gpui_rgb(border));
        }
        el
    }

    /// Clean Native text input field container (for search, address bar, `Run` prompt).
    pub fn text_input(
        &self,
        state: Interaction,
        value: impl Into<SharedString>,
        is_placeholder: bool,
    ) -> Div {
        let style = self.tokens.input(state);
        let text_color = if is_placeholder {
            self.tokens.colors.muted
        } else {
            style.text
        };
        let mut el = div()
            .h(px(f32::from(self.tokens.metrics.button_height)))
            .px(px(f32::from(self.tokens.metrics.gap_sm)))
            .rounded(px(f32::from(self.tokens.metrics.control_radius)))
            .bg(gpui_rgb(style.fill))
            .text_color(gpui_rgb(text_color))
            .flex()
            .items_center()
            .child(value.into());
        if let Some(focus) = style.focus {
            el = el.border_2().border_color(gpui_rgb(focus));
        } else if let Some(border) = style.border {
            el = el.border_1().border_color(gpui_rgb(border));
        }
        el
    }

    /// Clean Native Windows 11 pill toggle switch.
    pub fn toggle_switch(&self, checked: bool, state: Interaction) -> Div {
        let track_bg = if checked {
            self.tokens.colors.action
        } else {
            self.tokens.colors.hover
        };
        let thumb_bg = if checked {
            self.tokens.colors.action_text
        } else {
            self.tokens.colors.muted
        };
        let mut track = div()
            .w(px(36.0))
            .h(px(20.0))
            .p(px(2.0))
            .rounded(px(10.0))
            .bg(gpui_rgb(track_bg))
            .flex()
            .items_center();
        if checked {
            track = track.justify_end();
        } else {
            track = track.justify_start();
        }
        if state.keyboard_focus {
            track = track
                .border_2()
                .border_color(gpui_rgb(self.tokens.colors.focus));
        } else if !checked {
            track = track
                .border_1()
                .border_color(gpui_rgb(self.tokens.colors.edge));
        }
        track.child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .rounded(px(7.0))
                .bg(gpui_rgb(thumb_bg)),
        )
    }

    /// Subtle neutral status or count badge.
    pub fn badge(&self, text: impl Into<SharedString>) -> Div {
        div()
            .px(px(f32::from(self.tokens.metrics.gap_sm)))
            .py(px(2.0))
            .rounded(px(999.0))
            .bg(gpui_rgb(self.tokens.colors.selected))
            .border_1()
            .border_color(gpui_rgb(self.tokens.colors.rule))
            .text_size(px(f32::from(self.tokens.typography.caption_size)))
            .text_color(gpui_rgb(self.tokens.colors.ink))
            .child(text.into())
    }

    /// Keyboard shortcut keycap chip (e.g. `Win+V`, `Ctrl+K`).
    pub fn kbd_chip(&self, keys: impl Into<SharedString>) -> Div {
        div()
            .px(px(6.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .bg(gpui_rgb(self.tokens.colors.canvas))
            .border_1()
            .border_color(gpui_rgb(self.tokens.colors.edge))
            .text_size(px(f32::from(self.tokens.typography.caption_size)))
            .text_color(gpui_rgb(self.tokens.colors.muted))
            .child(keys.into())
    }

    /// Muted section heading for sidebars and settings groups.
    pub fn section_header(&self, title: impl Into<SharedString>) -> Div {
        div()
            .px(px(f32::from(self.tokens.metrics.gap_sm)))
            .py(px(f32::from(self.tokens.metrics.gap_xs)))
            .text_size(px(f32::from(self.tokens.typography.caption_size)))
            .text_color(gpui_rgb(self.tokens.colors.muted))
            .child(title.into())
    }

    /// 1px hairline horizontal divider.
    pub fn divider(&self) -> Div {
        div()
            .w_full()
            .h(px(f32::from(self.tokens.metrics.hairline_width)))
            .bg(gpui_rgb(self.tokens.colors.rule))
    }
}
