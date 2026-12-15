//! The installer window on `native-ui` 1.0 (`Frame`, `open_window`, Design controls).
//! Work runs on a background thread; the window only renders its current state.

use crate::{
    Manifest, Package,
    install::{self, Step},
};
use gpui::{prelude::*, *};
use native_ui::{
    ButtonKind, ColorScheme, Icon, Profile,
    gpui_kit::{
        Banner, Button, Frame, NativeTheme, Progress, Scroll, WindowSpec, dip, gpui_rgb, icon_in,
        init, open_window,
    },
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

    fn version_line(&self) -> String {
        let m = &self.manifest;
        match (&self.stage, self.mode) {
            (Stage::Done, Mode::Install) => format!("Версия {} готова к работе", m.version),
            (Stage::Done, Mode::Uninstall) => "Настройки и файлы пользователя сохранены".into(),
            (_, Mode::Uninstall) => format!("Установлена версия {}", m.version),
            (_, Mode::Install) => match &self.previous {
                Some(old) if *old == m.version => {
                    format!("Версия {} уже установлена — переустановка", m.version)
                }
                Some(old) => format!("Обновление {old} → {}", m.version),
                None => format!("Версия {}", m.version),
            },
        }
    }

    fn status(step: &Step) -> (String, Option<f32>) {
        match step {
            Step::Copying(share) => (
                format!("Копирование файлов · {:.0} %", share * 100.),
                Some(share * 0.8),
            ),
            Step::Closing => ("Закрытие работающего приложения".into(), Some(0.82)),
            Step::Replacing => ("Замена файлов".into(), Some(0.88)),
            Step::Registering => ("Регистрация в Windows".into(), Some(0.95)),
            Step::Removing => ("Удаление файлов".into(), Some(0.6)),
        }
    }

    fn button(
        id: &'static str,
        kind: ButtonKind,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
        action: fn(&mut Self, &mut Context<Self>),
    ) -> Button {
        Button::new(id, label)
            .kind(kind)
            .on_click(cx.listener(move |this, _, _, cx| action(this, cx)))
    }
}

/// The application's own sign from native. Design, by the last part of its identifier.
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = NativeTheme::get(cx);
        let c = theme.tokens.colors;
        let m = theme.tokens.metrics;
        let ty = theme.tokens.typography;

        let badge = match &self.stage {
            Stage::Done => Some(icon_in(Icon::Checkmark, c.success, cx)),
            Stage::Failed(_) => Some(icon_in(Icon::Warning, c.danger, cx)),
            _ => None,
        };

        let hero = div()
            .flex()
            .items_center()
            .gap(dip(m.gap_lg))
            .children(
                logo(&self.manifest.id, theme.scheme == ColorScheme::Dark)
                    .map(|sign| img(sign).flex_shrink_0().size(px(56.))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(dip(m.gap_xs))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(dip(m.gap_sm))
                            .child(
                                div()
                                    .text_size(dip(ty.heading_size))
                                    .line_height(px(f32::from(ty.heading_size) + 8.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.heading()),
                            )
                            .children(badge),
                    )
                    .child(
                        div()
                            .text_size(dip(ty.secondary_size))
                            .text_color(gpui_rgb(c.muted))
                            .child(self.version_line()),
                    )
                    .when(
                        matches!(self.stage, Stage::Ready)
                            && self.mode == Mode::Install
                            && !self.manifest.summary.is_empty(),
                        |d| {
                            d.child(
                                div()
                                    .pt(dip(m.gap_xs))
                                    .text_color(gpui_rgb(c.ink))
                                    .child(self.manifest.summary.clone()),
                            )
                        },
                    ),
            );

        let mut body = div()
            .w_full()
            .flex()
            .flex_col()
            .gap(dip(m.gap_md))
            .px(dip(m.gap_xl))
            .py(dip(m.gap_lg))
            .child(hero);

        match &self.stage {
            Stage::Ready => {
                let note = match self.mode {
                    Mode::Install => "Только для текущего пользователя, без прав администратора",
                    Mode::Uninstall => "Настройки и данные пользователя останутся на компьютере",
                };
                let detail = |label: &'static str, value: String| {
                    div()
                        .w_full()
                        .flex()
                        .flex_col()
                        .gap(dip(m.nav_item_gap))
                        .py(dip(m.gap_sm))
                        .border_b_1()
                        .border_color(gpui_rgb(c.rule))
                        .child(
                            div()
                                .text_size(dip(ty.secondary_size))
                                .font_weight(FontWeight(f32::from(ty.weight_medium)))
                                .text_color(gpui_rgb(c.ink))
                                .child(label),
                        )
                        .child(
                            div()
                                .w_full()
                                .min_w_0()
                                .text_size(dip(ty.secondary_size))
                                .text_color(gpui_rgb(c.muted))
                                .child(value),
                        )
                };
                let details = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(gpui_rgb(c.rule))
                    .child(detail("Папка", self.folder.display().to_string()))
                    .child(detail("Данные", note.to_owned()));
                body = body.child(details);
            }
            Stage::Working(step) => {
                let (label, share) = Self::status(step);
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(dip(m.gap_sm))
                        .p(dip(m.gap_md))
                        .rounded(dip(m.control_radius))
                        .bg(gpui_rgb(c.panel))
                        .border_1()
                        .border_color(gpui_rgb(c.rule))
                        .child(
                            div()
                                .text_size(dip(ty.secondary_size))
                                .text_color(gpui_rgb(c.muted))
                                .child(label),
                        )
                        .child(Progress::new(share)),
                );
            }
            Stage::Failed(error) => {
                body = body.child(Banner::new("setup-error", error.clone()).error());
            }
            Stage::Done => {}
        }

        let mut footer = div()
            .flex()
            .items_center()
            .justify_end()
            .gap(dip(m.gap_sm))
            .px(dip(m.gap_xl))
            .py(dip(m.gap_md))
            .border_t_1()
            .border_color(gpui_rgb(c.rule))
            .flex_shrink_0();

        match &self.stage {
            Stage::Working(_) => {
                footer = footer.child(
                    div()
                        .flex_1()
                        .text_size(dip(ty.secondary_size))
                        .text_color(gpui_rgb(c.muted))
                        .child("Не закрывайте окно до завершения"),
                );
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
                    .child(Self::button(
                        "cancel",
                        ButtonKind::Quiet,
                        "Отмена",
                        cx,
                        |this, cx| this.finish(false, cx),
                    ))
                    .child(Self::button(
                        "main",
                        if self.mode == Mode::Uninstall && !failed {
                            ButtonKind::Destructive
                        } else {
                            ButtonKind::Primary
                        },
                        main,
                        cx,
                        Self::start,
                    ));
            }
            Stage::Done => {
                if self.mode == Mode::Install {
                    footer = footer
                        .child(Self::button(
                            "close",
                            ButtonKind::Quiet,
                            "Закрыть",
                            cx,
                            |this, cx| this.finish(false, cx),
                        ))
                        .child(Self::button(
                            "main",
                            ButtonKind::Primary,
                            format!("Открыть {}", self.manifest.name),
                            cx,
                            |this, cx| this.finish(true, cx),
                        ));
                } else {
                    footer = footer.child(Self::button(
                        "main",
                        ButtonKind::Primary,
                        "Закрыть",
                        cx,
                        |this, cx| this.finish(false, cx),
                    ));
                }
            }
        }

        let content = div()
            .id("setup-root")
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                match event.keystroke.key.as_str() {
                    "enter" if this.focus.is_focused(window) => match this.stage {
                        Stage::Done => this.finish(this.mode == Mode::Install, cx),
                        _ => this.start(cx),
                    },
                    "escape" if !matches!(this.stage, Stage::Working(_)) => this.finish(false, cx),
                    _ => {}
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(Scroll::new("setup-body").child(body)),
            )
            .child(footer);

        let section = match self.mode {
            Mode::Install => format!("Установка · {}", self.manifest.name),
            Mode::Uninstall => format!("Удаление · {}", self.manifest.name),
        };
        Frame::new(section).content(content)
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
        init(Profile::DEFAULT, cx);
        open_window(
            WindowSpec::new(title, 560., 332.).min_size(520., 312.),
            cx,
            move |window, cx| {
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
                }
            },
        );
    });
}
