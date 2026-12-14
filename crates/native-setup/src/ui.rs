//! The installer window. Work runs on a thread; the window only shows its state.

use crate::{
    Manifest, Package,
    install::{self, Step},
};
use gpui::{prelude::*, *};
use native_ui::{
    Button, ColorScheme, Interaction,
    gpui_kit::{NativeTheme, gpui_rgb},
};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

/// What the window was opened for.
#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Install,
    Uninstall,
}

enum Stage {
    Ready,
    Working(Step),
    Done,
    Failed(String),
}

struct Setup {
    mode: Mode,
    manifest: Manifest,
    folder: PathBuf,
    previous: Option<String>,
    stage: Stage,
    package: Option<Package>,
    /// The update has already started the application again.
    restarted: Arc<AtomicBool>,
    focus: FocusHandle,
    _appearance: Subscription,
}

fn scheme(window: &Window) -> ColorScheme {
    match window.appearance() {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => ColorScheme::Dark,
        _ => ColorScheme::Light,
    }
}

impl Setup {
    fn start(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.stage, Stage::Ready | Stage::Failed(_)) {
            return;
        }
        self.stage = Stage::Working(match self.mode {
            Mode::Install => Step::Copying(0.),
            Mode::Uninstall => Step::Closing,
        });
        let (send, steps) = async_channel::unbounded::<Result<Step, Option<String>>>();
        let (manifest, folder, mode) = (self.manifest.clone(), self.folder.clone(), self.mode);
        let package = self.package.take();
        let restarted = self.restarted.clone();
        let (give_back, returned) = async_channel::bounded::<Option<Package>>(1);
        std::thread::spawn(move || {
            let progress = |step| {
                let _ = send.try_send(Ok(step));
            };
            let mut package = package;
            let result = match (mode, package.as_mut()) {
                (Mode::Install, Some(package)) => {
                    // An application that was running is started again, as in a silent update:
                    // closing this window must not leave a background program stopped.
                    install::install(package, &folder, progress).map(|was_running| {
                        if was_running {
                            install::launch(&manifest, &folder);
                            restarted.store(true, Ordering::Relaxed);
                        }
                    })
                }
                (Mode::Install, None) => Err("Файл установки недоступен.".into()),
                (Mode::Uninstall, _) => install::uninstall(&manifest, &folder, progress),
            };
            if let Err(error) = &result {
                install::log(&manifest, error);
            }
            let _ = give_back.try_send(package);
            let _ = send.try_send(Err(result.err()));
        });
        cx.spawn(async move |view, cx| {
            while let Ok(message) = steps.recv().await {
                let package = match &message {
                    Err(_) => returned.recv().await.ok().flatten(),
                    Ok(_) => None,
                };
                let alive = view.update(cx, |this, cx| {
                    match message {
                        Ok(step) => this.stage = Stage::Working(step),
                        Err(None) => this.stage = Stage::Done,
                        Err(Some(error)) => this.stage = Stage::Failed(error),
                    }
                    if package.is_some() {
                        this.package = package;
                    }
                    cx.notify();
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn finish(&mut self, open: bool, cx: &mut Context<Self>) {
        if open
            && self.mode == Mode::Install
            && matches!(self.stage, Stage::Done)
            && !self.restarted.load(Ordering::Relaxed)
        {
            install::launch(&self.manifest, &self.folder);
        }
        cx.quit();
    }

    fn heading(&self) -> String {
        let name = &self.manifest.name;
        match (&self.stage, self.mode, &self.previous) {
            (Stage::Done, Mode::Install, Some(_)) => format!("{name} обновлён"),
            (Stage::Done, Mode::Install, None) => format!("{name} установлен"),
            (Stage::Done, Mode::Uninstall, _) => format!("{name} удалён"),
            (Stage::Failed(_), Mode::Install, _) => format!("{name} не установлен"),
            (Stage::Failed(_), Mode::Uninstall, _) => format!("{name} не удалён"),
            (_, Mode::Uninstall, _) => format!("Удалить {name}?"),
            _ => name.clone(),
        }
    }

    fn detail(&self) -> String {
        let m = &self.manifest;
        match (&self.stage, self.mode) {
            (Stage::Failed(error), _) => error.clone(),
            (Stage::Done, Mode::Install) => format!("Версия {}", m.version),
            (Stage::Done, Mode::Uninstall) => "Настройки и данные остались на компьютере.".into(),
            (_, Mode::Uninstall) => {
                format!(
                    "Версия {}. Настройки и данные останутся на компьютере.",
                    m.version
                )
            }
            (_, Mode::Install) => match &self.previous {
                Some(old) if *old == m.version => {
                    format!("Версия {} уже стоит, файлы заменятся", m.version)
                }
                Some(old) => format!("Версия {old} → {}", m.version),
                None => format!("Версия {}", m.version),
            },
        }
    }

    fn status(step: &Step) -> (String, Option<f32>) {
        match step {
            Step::Copying(share) => (
                format!("Копирование файлов   {:.0} %", share * 100.),
                Some(share * 0.8),
            ),
            Step::Closing => ("Закрытие работающего приложения".into(), Some(0.82)),
            Step::Replacing => ("Замена файлов".into(), Some(0.88)),
            Step::Registering => ("Регистрация в Windows".into(), Some(0.95)),
            Step::Removing => ("Удаление файлов".into(), Some(0.6)),
        }
    }

    fn button(
        &self,
        theme: &NativeTheme,
        id: &'static str,
        role: Button,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
        action: fn(&mut Self, &mut Context<Self>),
    ) -> Stateful<Div> {
        let hovered = theme.tokens.button(
            role,
            Interaction {
                hovered: true,
                ..Default::default()
            },
        );
        theme
            .button(role, Interaction::default(), label)
            .id(id)
            .min_w(px(104.))
            .cursor_pointer()
            .hover(move |s| s.bg(gpui_rgb(hovered.fill)))
            .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
    }
}

/// The application's own sign from native. Design, by the last part of its identifier. None for an application Design has no sign for.
fn logo(id: &str, dark: bool) -> Option<Arc<Image>> {
    macro_rules! signs {
        ($($name:literal),*) => {
            match (id.rsplit('.').next()?, dark) {
                $(($name, false) => Some(&include_bytes!(concat!("../assets/apps/", $name, "-light.svg"))[..]),
                ($name, true) => Some(&include_bytes!(concat!("../assets/apps/", $name, "-dark.svg"))[..]),)*
                _ => None,
            }
        };
    }
    static SIGNS: Mutex<Vec<(String, bool, Arc<Image>)>> = Mutex::new(Vec::new());
    let mut signs = SIGNS.lock().ok()?;
    if let Some((.., image)) = signs
        .iter()
        .find(|(name, shade, _)| name == id && *shade == dark)
    {
        return Some(image.clone());
    }
    let bytes = signs!(
        "hub", "path", "flow", "pack", "srez", "clip", "run", "ctrl", "shift"
    )?;
    let image = Arc::new(Image::from_bytes(ImageFormat::Svg, bytes.to_vec()));
    signs.push((id.into(), dark, image.clone()));
    Some(image)
}

impl Render for Setup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = NativeTheme::new(scheme(window));
        let c = theme.tokens.colors;
        let m = theme.tokens.metrics;
        let gap = |v: u16| px(f32::from(v));

        let title = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(gap(m.gap_xs))
            .child(
                div()
                    .text_size(px(28.))
                    .line_height(px(36.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.heading()),
            )
            .child(
                div()
                    .text_color(gpui_rgb(match self.stage {
                        Stage::Failed(_) => c.danger,
                        _ => c.muted,
                    }))
                    .child(self.detail()),
            );
        let mut body = div()
            .flex_1()
            .flex()
            .flex_col()
            .justify_center()
            .gap(gap(m.gap_sm))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(gap(m.gap_lg))
                    .children(
                        logo(&self.manifest.id, theme.scheme == ColorScheme::Dark)
                            .map(|sign| img(sign).flex_shrink_0().size(px(56.))),
                    )
                    .child(title),
            );
        if matches!(self.stage, Stage::Ready)
            && self.mode == Mode::Install
            && !self.manifest.summary.is_empty()
        {
            body = body.child(div().pt(gap(m.gap_sm)).child(self.manifest.summary.clone()));
        }

        let mut footer = div()
            .flex()
            .items_center()
            .gap(gap(m.gap_sm))
            .h(gap(m.button_height));
        match &self.stage {
            Stage::Working(step) => {
                let (label, share) = Self::status(step);
                footer = div()
                    .flex()
                    .flex_col()
                    .justify_end()
                    .gap(gap(m.gap_sm))
                    .h(gap(m.button_height))
                    .child(div().text_color(gpui_rgb(c.muted)).child(label))
                    .child(theme.progress(share.unwrap_or(0.)));
            }
            Stage::Ready | Stage::Failed(_) => {
                let failed = matches!(self.stage, Stage::Failed(_));
                let main = match (failed, self.mode, &self.previous) {
                    (true, ..) => "Повторить",
                    (_, Mode::Uninstall, _) => "Удалить",
                    (_, _, Some(_)) => "Обновить",
                    _ => "Установить",
                };
                footer = footer
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(gap(theme.tokens.typography.secondary_size))
                            .text_color(gpui_rgb(c.muted))
                            .child(self.folder.display().to_string()),
                    )
                    .child(self.button(
                        &theme,
                        "cancel",
                        Button::Quiet,
                        "Отмена",
                        cx,
                        |this, cx| this.finish(false, cx),
                    ))
                    .child(self.button(
                        &theme,
                        "main",
                        if self.mode == Mode::Uninstall && !failed {
                            Button::Destructive
                        } else {
                            Button::Primary
                        },
                        main,
                        cx,
                        Self::start,
                    ));
            }
            Stage::Done => {
                footer = footer.child(div().flex_1());
                if self.mode == Mode::Install {
                    footer = footer
                        .child(self.button(
                            &theme,
                            "close",
                            Button::Quiet,
                            "Закрыть",
                            cx,
                            |this, cx| this.finish(false, cx),
                        ))
                        .child(self.button(
                            &theme,
                            "main",
                            Button::Primary,
                            format!("Открыть {}", self.manifest.name),
                            cx,
                            |this, cx| this.finish(true, cx),
                        ));
                } else {
                    footer = footer.child(self.button(
                        &theme,
                        "main",
                        Button::Primary,
                        "Закрыть",
                        cx,
                        |this, cx| this.finish(false, cx),
                    ));
                }
            }
        }

        theme
            .window_surface()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                match event.keystroke.key.as_str() {
                    "enter" => match this.stage {
                        Stage::Done => this.finish(this.mode == Mode::Install, cx),
                        _ => this.start(cx),
                    },
                    "escape" if !matches!(this.stage, Stage::Working(_)) => this.finish(false, cx),
                    _ => {}
                }
            }))
            .bg(gpui_rgb(c.canvas))
            .p(gap(m.gap_xl))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(gap(m.gap_sm))
                    .child(theme.mark(22.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("native."))
                    .child(div().text_color(gpui_rgb(c.muted)).child(match self.mode {
                        Mode::Install => "Установка",
                        Mode::Uninstall => "Удаление",
                    })),
            )
            .child(body)
            .child(footer)
    }
}

/// Opens the window and returns when it is closed.
pub fn run(mode: Mode, package: Package, folder: PathBuf) {
    let manifest = package.manifest.clone();
    let previous = install::installed_version(&manifest);
    let title = format!(
        "native. / {} {}",
        if mode == Mode::Install {
            "Установка"
        } else {
            "Удаление"
        },
        manifest.name
    );
    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(560.), px(340.)),
                cx,
            ))),
            window_min_size: Some(size(px(560.), px(340.))),
            is_resizable: false,
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let opened = cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                // Closing in the middle would leave the application half replaced.
                let view: WeakEntity<Setup> = cx.entity().downgrade();
                window.on_window_should_close(cx, move |_, cx| {
                    view.upgrade()
                        .is_none_or(|view| !matches!(view.read(cx).stage, Stage::Working(_)))
                });
                Setup {
                    mode,
                    manifest,
                    folder,
                    previous,
                    stage: Stage::Ready,
                    package: Some(package),
                    restarted: Arc::default(),
                    focus,
                    _appearance: cx.observe_window_appearance(window, |_, _, cx| cx.notify()),
                }
            })
        });
        cx.spawn(async move |cx| match opened.await {
            Ok(handle) => cx.update(|app| {
                let _ = handle.update(app, |_, window, _| window.activate_window());
            }),
            Err(error) => {
                eprintln!("native-setup: {error:#}");
                cx.update(|app| app.quit());
            }
        })
        .detach();
    });
}
