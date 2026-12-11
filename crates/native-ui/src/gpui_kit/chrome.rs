//! Window chrome primitives: root Mica frame, custom Win11 titlebar, sidebar, toolbar, status bar.

use super::{NativeTheme, gpui_rgb};
use gpui::{Div, SharedString, div, prelude::*, px};

impl NativeTheme {
    /// Clean Native root window container using `canvas` Mica base layer.
    pub fn window_surface(&self) -> Div {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(gpui_rgb(self.tokens.colors.canvas))
            .text_color(gpui_rgb(self.tokens.colors.ink))
            .font_family(self.tokens.typography.family)
            .text_size(px(f32::from(self.tokens.typography.body_size)))
    }

    /// Clean Native Windows 11 titlebar with app title and right-aligned action slot.
    pub fn titlebar(&self, title: impl Into<SharedString>, subtitle: Option<SharedString>) -> Div {
        let mut left = div()
            .flex()
            .items_center()
            .gap(px(f32::from(self.tokens.metrics.gap_sm)))
            .child(
                div()
                    .text_size(px(f32::from(self.tokens.typography.body_size)))
                    .text_color(gpui_rgb(self.tokens.colors.ink))
                    .child(title.into()),
            );
        if let Some(sub) = subtitle {
            left = left.child(
                div()
                    .text_size(px(f32::from(self.tokens.typography.secondary_size)))
                    .text_color(gpui_rgb(self.tokens.colors.muted))
                    .child(sub),
            );
        }
        div()
            .h(px(f32::from(self.tokens.metrics.toolbar_height)))
            .w_full()
            .px(px(f32::from(self.tokens.metrics.gap_md)))
            .bg(gpui_rgb(self.tokens.colors.canvas))
            .border_b_1()
            .border_color(gpui_rgb(self.tokens.colors.rule))
            .flex()
            .items_center()
            .justify_between()
            .child(left)
    }

    /// Left navigation rail (`sidebar_width` wide, `panel` surface).
    pub fn sidebar(&self) -> Div {
        div()
            .w(px(f32::from(self.tokens.metrics.sidebar_width)))
            .h_full()
            .p(px(f32::from(self.tokens.metrics.gap_sm)))
            .bg(gpui_rgb(self.tokens.colors.panel))
            .border_r_1()
            .border_color(gpui_rgb(self.tokens.colors.rule))
            .flex()
            .flex_col()
            .gap(px(f32::from(self.tokens.metrics.gap_xs)))
    }

    /// Horizontal command toolbar (`toolbar_height`, `paper` surface).
    pub fn toolbar(&self) -> Div {
        div()
            .h(px(f32::from(self.tokens.metrics.toolbar_height)))
            .w_full()
            .px(px(f32::from(self.tokens.metrics.gap_md)))
            .bg(gpui_rgb(self.tokens.colors.paper))
            .border_b_1()
            .border_color(gpui_rgb(self.tokens.colors.rule))
            .flex()
            .items_center()
            .gap(px(f32::from(self.tokens.metrics.gap_sm)))
    }

    /// Compact bottom status bar.
    pub fn status_bar(&self, left: impl Into<SharedString>, right: impl Into<SharedString>) -> Div {
        div()
            .h(px(f32::from(self.tokens.metrics.compact_height)))
            .w_full()
            .px(px(f32::from(self.tokens.metrics.gap_md)))
            .bg(gpui_rgb(self.tokens.colors.canvas))
            .border_t_1()
            .border_color(gpui_rgb(self.tokens.colors.rule))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(f32::from(self.tokens.typography.caption_size)))
            .text_color(gpui_rgb(self.tokens.colors.muted))
            .child(left.into())
            .child(right.into())
    }
}
