//! Built-in Clean Native Windows 11 GPUI showcase view demonstrating every kit primitive.

use super::{NativeTheme, gpui_rgb};
use crate::{Button, ColorScheme, Interaction};
use gpui::{Context, Window, div, prelude::*, px};

/// Interactive Clean Native showcase root view with live light/dark switching.
pub struct ShowcaseView {
    pub scheme: ColorScheme,
    pub compact_rows: bool,
}

impl Default for ShowcaseView {
    fn default() -> Self {
        Self::new()
    }
}

impl ShowcaseView {
    pub const fn new() -> Self {
        Self {
            scheme: ColorScheme::Dark,
            compact_rows: false,
        }
    }
}

impl Render for ShowcaseView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = NativeTheme::new(self.scheme);
        let toggle_label = match self.scheme {
            ColorScheme::Light => "Dark",
            ColorScheme::Dark => "Light",
        };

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
                                    .button(Button::Quiet, Interaction::default(), toggle_label)
                                    .id("theme-toggle")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.scheme = match this.scheme {
                                            ColorScheme::Light => ColorScheme::Dark,
                                            ColorScheme::Dark => ColorScheme::Light,
                                        };
                                        cx.notify();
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
                                theme
                                    .list_row(Interaction {
                                        selected: true,
                                        ..Default::default()
                                    })
                                    .child("Path")
                                    .child(theme.badge("Файлы")),
                            )
                            .child(
                                theme
                                    .list_row(Interaction::default())
                                    .child("Clip")
                                    .child(theme.kbd_chip("Win+V")),
                            )
                            .child(
                                theme
                                    .list_row(Interaction::default())
                                    .child("Run")
                                    .child(theme.kbd_chip("Alt+Space")),
                            )
                            .child(
                                theme
                                    .list_row(Interaction::default())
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
                                                        Interaction::default(),
                                                    )
                                                    .id("compact-toggle")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.compact_rows = !this.compact_rows;
                                                        cx.notify();
                                                    })),
                                            ),
                                    ),
                            ),
                    ),
            )
            .child(theme.status_bar("4 элемента · Clean Native v2.0.0", "GPUI + Mica Alt"))
    }
}
