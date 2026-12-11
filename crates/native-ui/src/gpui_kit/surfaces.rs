//! Layered Clean Native surfaces: cards, popups, list rows, and tab items.

use super::{NativeTheme, gpui_rgb};
use crate::Interaction;
use gpui::{Div, SharedString, div, prelude::*, px};

impl NativeTheme {
    /// Clean Native content card on `raised` surface with 1px `rule` border.
    pub fn card(&self) -> Div {
        div()
            .p(px(f32::from(self.tokens.metrics.gap_md)))
            .rounded(px(f32::from(self.tokens.metrics.popup_radius)))
            .bg(gpui_rgb(self.tokens.colors.raised))
            .border_1()
            .border_color(gpui_rgb(self.tokens.colors.rule))
            .flex()
            .flex_col()
            .gap(px(f32::from(self.tokens.metrics.gap_sm)))
    }

    /// Clean Native raised popup/palette container (for `Run`, `Clip`, `Ctrl`, `Srez` toolbar).
    pub fn popup_surface(&self) -> Div {
        div()
            .p(px(f32::from(self.tokens.metrics.gap_sm)))
            .bg(gpui_rgb(self.tokens.colors.raised))
            .border_1()
            .border_color(gpui_rgb(self.tokens.colors.edge))
            .rounded(px(f32::from(self.tokens.metrics.popup_radius)))
    }

    /// Clean Native list row for `Path`, `Clip`, `Run`, and sidebar navigation.
    pub fn list_row(&self, state: Interaction) -> Div {
        self.list_row_with_height(state, self.tokens.metrics.row_height)
    }

    /// Compact list row (`compact_height` = 28 DIP) for dense sidebar/list views.
    pub fn list_row_compact(&self, state: Interaction) -> Div {
        self.list_row_with_height(state, self.tokens.metrics.compact_height)
    }

    fn list_row_with_height(&self, state: Interaction, height: u16) -> Div {
        let style = self.tokens.row(state);
        let mut el = div()
            .h(px(f32::from(height)))
            .px(px(f32::from(self.tokens.metrics.gap_sm)))
            .rounded(px(f32::from(self.tokens.metrics.control_radius)))
            .bg(gpui_rgb(style.fill))
            .text_color(gpui_rgb(style.text))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(f32::from(self.tokens.metrics.gap_sm)));
        if let Some(focus) = style.focus {
            el = el.border_2().border_color(gpui_rgb(focus));
        }
        el
    }

    /// Clean Native tab pill for multi-tab windows like `Path`.
    pub fn tab_item(&self, label: impl Into<SharedString>, active: bool) -> Div {
        let bg = if active {
            self.tokens.colors.raised
        } else {
            self.tokens.colors.canvas
        };
        let text = if active {
            self.tokens.colors.ink
        } else {
            self.tokens.colors.muted
        };
        let mut el = div()
            .h(px(f32::from(self.tokens.metrics.compact_height)))
            .px(px(f32::from(self.tokens.metrics.gap_md)))
            .rounded(px(f32::from(self.tokens.metrics.control_radius)))
            .bg(gpui_rgb(bg))
            .text_color(gpui_rgb(text))
            .text_size(px(f32::from(self.tokens.typography.secondary_size)))
            .flex()
            .items_center()
            .child(label.into());
        if active {
            el = el
                .border_1()
                .border_color(gpui_rgb(self.tokens.colors.rule));
        }
        el
    }

    /// Flat Windows 11 NavigationView item with 3px vertical accent indicator when active.
    pub fn nav_item(&self, label: impl Into<SharedString>, active: bool) -> Div {
        let bg = if active {
            self.tokens.colors.selected
        } else {
            self.tokens.colors.panel
        };
        let mut el = div()
            .h(px(f32::from(self.tokens.metrics.row_height)))
            .px(px(f32::from(self.tokens.metrics.gap_sm)))
            .rounded(px(f32::from(self.tokens.metrics.control_radius)))
            .bg(gpui_rgb(bg))
            .text_color(gpui_rgb(self.tokens.colors.ink))
            .text_size(px(f32::from(self.tokens.typography.body_size)))
            .flex()
            .items_center()
            .gap(px(f32::from(self.tokens.metrics.gap_sm)));
        if active {
            el = el.child(
                div()
                    .w(px(3.0))
                    .h(px(16.0))
                    .rounded(px(2.0))
                    .bg(gpui_rgb(self.tokens.colors.action)),
            );
        }
        el.child(label.into())
    }

    /// Flat Windows 11 Fluent settings row (`panel` surface, 1px `rule` border, right chevron).
    pub fn settings_row(
        &self,
        title: impl Into<SharedString>,
        subtitle: impl Into<SharedString>,
    ) -> Div {
        div()
            .w_full()
            .px(px(f32::from(self.tokens.metrics.gap_lg)))
            .py(px(f32::from(self.tokens.metrics.gap_md)))
            .rounded(px(f32::from(self.tokens.metrics.control_radius)))
            .bg(gpui_rgb(self.tokens.colors.panel))
            .border_1()
            .border_color(gpui_rgb(self.tokens.colors.rule))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(f32::from(self.tokens.typography.body_size)))
                            .text_color(gpui_rgb(self.tokens.colors.ink))
                            .child(title.into()),
                    )
                    .child(
                        div()
                            .text_size(px(f32::from(self.tokens.typography.secondary_size)))
                            .text_color(gpui_rgb(self.tokens.colors.muted))
                            .child(subtitle.into()),
                    ),
            )
            .child(
                div()
                    .text_size(px(f32::from(self.tokens.typography.secondary_size)))
                    .text_color(gpui_rgb(self.tokens.colors.muted))
                    .child("›"),
            )
    }
}
