//! Built-in Clean Native Windows 11 GPUI showcase view demonstrating every kit primitive.

use super::{NativeTheme, gpui_rgb};
use crate::{Button, ColorScheme, Interaction};
use gpui::{Context, Div, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

/// Interactive Clean Native showcase root view with live light/dark switching and keyboard focus.
pub struct ShowcaseView {
    pub scheme: ColorScheme,
    pub compact_rows: bool,
    theme_focus: FocusHandle,
    compact_focus: FocusHandle,
}

impl ShowcaseView {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            scheme: ColorScheme::Dark,
            compact_rows: false,
            theme_focus: cx.focus_handle(),
            compact_focus: cx.focus_handle(),
        }
    }

    fn toggle_scheme(&mut self, cx: &mut Context<Self>) {
        self.scheme = match self.scheme {
            ColorScheme::Light => ColorScheme::Dark,
            ColorScheme::Dark => ColorScheme::Light,
        };
        cx.notify();
    }

    fn toggle_compact(&mut self, cx: &mut Context<Self>) {
        self.compact_rows = !self.compact_rows;
        cx.notify();
    }

    fn row(&self, theme: &NativeTheme, state: Interaction) -> Div {
        if self.compact_rows {
            theme.list_row_compact(state)
        } else {
            theme.list_row(state)
        }
    }
}

fn is_activate_key(event: &KeyDownEvent) -> bool {
    matches!(event.keystroke.key.as_str(), "enter" | "space")
}

impl Render for ShowcaseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = NativeTheme::new(self.scheme);
        let toggle_label = match self.scheme {
            ColorScheme::Light => "Dark",
            ColorScheme::Dark => "Light",
        };
        let theme_focused = self.theme_focus.is_focused(window);
        let compact_focused = self.compact_focus.is_focused(window);

        theme
            .window_surface()
            .child(
                theme
                    .titlebar("native. Showcase", Some("Clean Native Win11".into()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(theme.kbd_chip("Ctrl+K"))
                            .child(
                                theme
                                    .button(
                                        Button::Quiet,
                                        Interaction {
                                            keyboard_focus: theme_focused,
                                            ..Default::default()
                                        },
                                        toggle_label,
                                    )
                                    .id("theme-toggle")
                                    .track_focus(&self.theme_focus)
                                    .tab_stop(true)
                                    .on_click(cx.listener(|this, _, _, cx| this.toggle_scheme(cx)))
                                    .on_key_down(cx.listener(|this, event, _, cx| {
                                        if is_activate_key(event) {
                                            this.toggle_scheme(cx);
                                        }
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .child(
                        theme
                            .sidebar()
                            .child(theme.section_header("КОМПОНЕНТЫ"))
                            .child(
                                self.row(
                                    &theme,
                                    Interaction {
                                        selected: true,
                                        ..Default::default()
                                    },
                                )
                                .child("Path")
                                .child(theme.badge("Файлы")),
                            )
                            .child(
                                self.row(&theme, Interaction::default())
                                    .child("Clip")
                                    .child(theme.kbd_chip("Win+V")),
                            )
                            .child(
                                self.row(&theme, Interaction::default())
                                    .child("Run")
                                    .child(theme.kbd_chip("Alt+Space")),
                            )
                            .child(
                                self.row(&theme, Interaction::default())
                                    .child("Srez")
                                    .child(theme.kbd_chip("PrtSc")),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .bg(gpui_rgb(theme.tokens.colors.paper))
                            .p(px(16.0))
                            .flex()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .child(theme.tab_item("Документы", true))
                                    .child(theme.tab_item("Проекты", false))
                                    .child(theme.tab_item("Загрузки", false)),
                            )
                            .child(theme.text_input(
                                Interaction {
                                    keyboard_focus: true,
                                    ..Default::default()
                                },
                                "Поиск в native-rs...",
                                true,
                            ))
                            .child(
                                theme
                                    .card()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(theme.button(
                                                Button::Primary,
                                                Interaction::default(),
                                                "Открыть",
                                            ))
                                            .child(theme.button(
                                                Button::Quiet,
                                                Interaction::default(),
                                                "Свойства",
                                            ))
                                            .child(theme.button(
                                                Button::Destructive,
                                                Interaction::default(),
                                                "Удалить",
                                            )),
                                    )
                                    .child(theme.divider())
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child("Компактные строки списка")
                                            .child(
                                                theme
                                                    .toggle_switch(
                                                        self.compact_rows,
                                                        Interaction {
                                                            keyboard_focus: compact_focused,
                                                            ..Default::default()
                                                        },
                                                    )
                                                    .id("compact-toggle")
                                                    .track_focus(&self.compact_focus)
                                                    .tab_stop(true)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.toggle_compact(cx);
                                                    }))
                                                    .on_key_down(cx.listener(
                                                        |this, event, _, cx| {
                                                            if is_activate_key(event) {
                                                                this.toggle_compact(cx);
                                                            }
                                                        },
                                                    )),
                                            ),
                                    ),
                            ),
                    ),
            )
            .child(theme.status_bar("4 элемента · Clean Native v2.0.0", "GPUI + Mica Alt"))
    }
}
