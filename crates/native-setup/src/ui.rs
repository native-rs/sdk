//! App Installer-style window using ordinary Win32 controls. No GPU runtime is initialized.
//!
//! The HWND only presents the engine's stages. Install/upgrade/remove stay on a worker; no
//! files or registry values change when the confirmation window is only opened or dismissed.

mod launch;

use crate::{
    Manifest, Package,
    install::{self, Step},
};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{Arc, Mutex, mpsc},
};
use windows_sys::{
    Win32::{
        Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{Dwm::*, Gdi::*},
        System::{
            LibraryLoader::GetModuleHandleW,
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::*,
            HiDpi::*,
            Input::KeyboardAndMouse::{GetFocus, SetFocus, VK_ESCAPE, VK_RETURN},
            WindowsAndMessaging::*,
        },
    },
    core::{PCWSTR, w},
};

const WIDTH: i32 = 568;
const HEIGHT: i32 = 284;
const FOOTER: i32 = 63;
const STYLE: WINDOW_STYLE = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
const WM_STEP: u32 = WM_APP + 1;
const WM_RESULT: u32 = WM_APP + 2;
const PRIMARY: u16 = IDOK as u16;
const SECONDARY: u16 = IDCANCEL as u16;
const LAUNCH: u16 = 101;
const PROGRESS: u16 = 102;
const HEADING: u16 = 111;
const DETAIL: u16 = 112;
const SUBDETAIL: u16 = 113;
const VERSION: u16 = 121;
const STATUS: u16 = 114;
const BST_CHECKED: usize = 1;
// Static styles are defined in the Win32 SDK, but not exported in windows-sys.
const SS_NOPREFIX: WINDOW_STYLE = 0x0080;
const SS_ENDELLIPSIS: WINDOW_STYLE = 0x4000;
// These controls never depend on the execution stage. WS_CHILD alone is hidden.
const FIXED_TEXT: WINDOW_STYLE = WS_VISIBLE | SS_NOPREFIX;
const DETAIL_TOP: i32 = 142;
const SUBDETAIL_TOP: i32 = 175;
const ERROR_DETAIL_BOTTOM: i32 = 193;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Install,
    Uninstall,
}

enum Stage {
    Ready,
    // Copying is the only stage for which the engine supplies a real percentage.
    Working(Step),
    Done,
    Failed(String),
}

struct State {
    stage: Stage,
    auto_launch: bool,
    exit: i32,
}

struct Ui {
    mode: Mode,
    manifest: Manifest,
    folder: PathBuf,
    previous: Option<String>,
    package: Arc<Mutex<Package>>,
    title: Vec<u16>,
    state: RefCell<State>,
    latest_step: Arc<Mutex<Option<Step>>>,
    tx: mpsc::Sender<Result<(), String>>,
    rx: mpsc::Receiver<Result<(), String>>,
    dpi: Cell<u32>,
    colors: RefCell<Colors>,
    fonts: RefCell<Fonts>,
    launch_default: bool,
}

impl Ui {
    fn ready_action(&self) -> &'static str {
        match (self.mode, self.previous.is_some()) {
            (Mode::Uninstall, _) => "Удалить",
            (Mode::Install, false) => "Установить",
            (Mode::Install, true) => "Обновить",
        }
    }

    fn working_title(&self) -> &'static str {
        match (self.mode, self.previous.is_some()) {
            (Mode::Uninstall, _) => "Удаление:",
            (Mode::Install, false) => "Установка:",
            (Mode::Install, true) => "Обновление:",
        }
    }

    // Only the known non-integrating Path recipe gets this specific promise. Older packages
    // can still opt into OS integration from their legacy recipe. No fake opt-in controls.
    fn path_without_takeover(&self) -> bool {
        self.manifest.id == "native.path"
            && self.manifest.register == ["--native-register-preview"]
            && self.manifest.commands.is_empty()
            && self.manifest.registry.is_empty()
            && self.manifest.keys.is_empty()
    }

    fn version(&self) -> String {
        match (self.mode, &self.previous) {
            (Mode::Install, Some(old)) if old != &self.manifest.version => {
                format!("{old} → {}", self.manifest.version)
            }
            _ => self.manifest.version.clone(),
        }
    }

    fn layout(&self, hwnd: HWND) {
        let scale = |p| dip(p, self.dpi.get());
        let client = client(hwnd);
        let width = client.right.max(scale(340));
        let height = client.bottom;
        let footer = height - scale(FOOTER);
        let set = |id, x, y, w: i32, h| place(hwnd, id, x, y, w.max(1), h);
        let text_width = (width - scale(48)).max(1);
        // The now-visible publisher value must not clip the parent-painted
        // mark: use the same inset right edge as the heading.
        let header_right = width - scale(88);
        set(
            HEADING,
            scale(24),
            scale(15),
            header_right - scale(24),
            scale(39),
        );
        for (row, label, value) in [(0, 120, 123), (1, 124, VERSION), (2, 125, 126)] {
            let y = scale(63 + 21 * row);
            set(label, scale(24), y, scale(89), scale(20));
            set(value, scale(117), y, header_right - scale(117), scale(20));
        }
        self.layout_detail(hwnd);
        set(
            SUBDETAIL,
            scale(24),
            scale(SUBDETAIL_TOP),
            text_width,
            scale(25),
        );
        set(PROGRESS, scale(24), scale(176), text_width, scale(5).max(3));
        set(STATUS, scale(24), footer + scale(21), text_width, scale(20));
        set(
            LAUNCH,
            scale(24),
            footer + scale(15),
            width - scale(274),
            scale(34),
        );
        set(
            SECONDARY,
            width - scale(231),
            footer + scale(15),
            scale(88),
            scale(34),
        );
        set(
            PRIMARY,
            width - scale(135),
            footer + scale(15),
            scale(111),
            scale(34),
        );
    }

    fn layout_detail(&self, hwnd: HWND) {
        let scale = |p| dip(p, self.dpi.get());
        // Keep ordinary copy above the independent note/progress band even
        // after DPI rounding. Only an error gets that band's extra space.
        let bottom = if matches!(self.state.borrow().stage, Stage::Failed(_)) {
            ERROR_DETAIL_BOTTOM
        } else {
            SUBDETAIL_TOP
        };
        let width = client(hwnd).right.max(scale(340));
        let top = scale(DETAIL_TOP);
        place(
            hwnd,
            DETAIL,
            scale(24),
            top,
            width - scale(48),
            scale(bottom) - top,
        );
    }

    fn refresh(&self, hwnd: HWND) {
        let state = self.state.borrow();
        let working = matches!(state.stage, Stage::Working(_));
        let ready = matches!(state.stage, Stage::Ready);
        let done = matches!(state.stage, Stage::Done);
        let can_open = self.mode == Mode::Install;
        let (heading, detail, note, primary, progress) = match &state.stage {
            Stage::Ready => {
                let (detail, note) = match (self.mode, &self.previous) {
                    (Mode::Uninstall, _) => (
                        "Файлы программы будут удалены.".into(),
                        "Настройки приложения и личные файлы останутся.".into(),
                    ),
                    (Mode::Install, Some(_)) if !self.manifest.keep.is_empty() => (
                        "Установленные файлы будут обновлены. Настройки сохранятся.".into(),
                        if self.path_without_takeover() {
                            "Интеграции Path не переключаются."
                        } else {
                            ""
                        }
                        .into(),
                    ),
                    (Mode::Install, Some(_)) => {
                        ("Установленные файлы будут обновлены.".into(), String::new())
                    }
                    (Mode::Install, None) if self.path_without_takeover() => (
                        "Открытие папок и системные диалоги останутся как сейчас.".into(),
                        "Их можно изменить позже в настройках Path.".into(),
                    ),
                    (Mode::Install, None) => (
                        "Программа устанавливается для текущего пользователя.".into(),
                        self.manifest.summary.clone(),
                    ),
                };
                (
                    format!("{} {}?", self.ready_action(), self.manifest.name),
                    detail,
                    note,
                    self.ready_action(),
                    None,
                )
            }
            Stage::Working(step) => {
                let (text, share) = match step {
                    Step::Copying(amount) => {
                        let amount = (amount.clamp(0., 1.) * 100.).round() as usize;
                        (format!("Копируем файлы · {amount}%"), Some(amount))
                    }
                    Step::Closing => ("Ожидаем закрытия приложения…".into(), None),
                    Step::Replacing => ("Применяем изменения…".into(), None),
                    Step::Registering => ("Завершаем установку…".into(), None),
                    Step::Removing => ("Удаляем файлы…".into(), None),
                };
                (
                    format!("{} {}", self.working_title(), self.manifest.name),
                    text,
                    String::new(),
                    "",
                    share,
                )
            }
            Stage::Done => (
                "Готово".into(),
                format!(
                    "{} {}.",
                    self.manifest.name,
                    match (self.mode, self.previous.is_some()) {
                        (Mode::Uninstall, _) => "удалён",
                        (Mode::Install, false) => "установлен",
                        (Mode::Install, true) => "обновлён",
                    }
                ),
                String::new(),
                "Открыть",
                None,
            ),
            Stage::Failed(error) => (
                match self.mode {
                    Mode::Uninstall => "Не удалось удалить",
                    Mode::Install if self.previous.is_some() => "Не удалось обновить",
                    Mode::Install => "Не удалось установить",
                }
                .into(),
                error.clone(),
                String::new(),
                "Повторить",
                None,
            ),
        };
        drop(state);
        set_text(hwnd, HEADING, &heading);
        set_text(hwnd, DETAIL, &detail);
        set_text(hwnd, SUBDETAIL, &note);
        set_text(hwnd, PRIMARY, primary);
        set_text(
            hwnd,
            SECONDARY,
            if ready {
                "Отмена"
            } else {
                "Закрыть"
            },
        );
        show(hwnd, SUBDETAIL, !note.is_empty());
        show(hwnd, LAUNCH, ready && can_open);
        show(hwnd, PRIMARY, !working && (!done || can_open));
        show(hwnd, SECONDARY, !working);
        show(hwnd, STATUS, working);
        show(hwnd, PROGRESS, working);
        self.layout_detail(hwnd);
        unsafe {
            EnableMenuItem(
                GetSystemMenu(hwnd, 0),
                SC_CLOSE,
                MF_BYCOMMAND | if working { MF_GRAYED } else { MF_ENABLED },
            );
            DrawMenuBar(hwnd);
        }
        self.update_progress(hwnd, progress);
    }

    fn update_progress(&self, hwnd: HWND, progress: Option<usize>) {
        let bar = control(hwnd, PROGRESS);
        unsafe {
            let old = GetWindowLongW(bar, GWL_STYLE) as u32;
            let style = if progress.is_none() {
                old | PBS_MARQUEE
            } else {
                old & !PBS_MARQUEE
            };
            // Transitions happen only at stage boundaries; repeated WM_STEP messages just
            // update the existing position, not the HWND style or the animation timer.
            if progress.is_none() {
                if style != old {
                    SetWindowLongW(bar, GWL_STYLE, style as i32);
                    SendMessageW(bar, PBM_SETMARQUEE, 1, 0);
                }
            } else if style != old {
                SendMessageW(bar, PBM_SETMARQUEE, 0, 0);
                SetWindowLongW(bar, GWL_STYLE, style as i32);
            }
            if let Some(position) = progress {
                SendMessageW(bar, PBM_SETPOS, position, 0);
            }
            if !matches!(self.state.borrow().stage, Stage::Working(_)) && style & PBS_MARQUEE != 0 {
                SendMessageW(bar, PBM_SETMARQUEE, 0, 0);
                SetWindowLongW(bar, GWL_STYLE, (style & !PBS_MARQUEE) as i32);
            }
        }
    }

    fn begin(&self, hwnd: HWND) {
        if !matches!(self.state.borrow().stage, Stage::Ready | Stage::Failed(_)) {
            return;
        }
        let auto_launch = unsafe {
            SendMessageW(control(hwnd, LAUNCH), BM_GETCHECK, 0, 0) as usize == BST_CHECKED
        };
        {
            let mut s = self.state.borrow_mut();
            s.auto_launch = auto_launch;
            s.stage = Stage::Working(if self.mode == Mode::Install {
                Step::Copying(0.)
            } else {
                Step::Closing
            });
        }
        self.refresh(hwnd);

        let mode = self.mode;
        let manifest = self.manifest.clone();
        let folder = self.folder.clone();
        let sender = self.tx.clone();
        let latest = self.latest_step.clone();
        let package = self.package.clone();
        // HWND is an opaque identifier used only to PostMessage from this worker. The window
        // does not close until the worker has sent its result. No pointer crosses WM_APP.
        let target = hwnd as usize;
        let job = std::thread::Builder::new()
            .name("native-setup-worker".into())
            .spawn(move || {
                let post = |message| unsafe { PostMessageW(target as HWND, message, 0, 0) };
                let progress = |step| {
                    let queued = {
                        let mut pending = latest.lock().unwrap_or_else(|e| e.into_inner());
                        pending.replace(step).is_some()
                    };
                    if !queued {
                        post(WM_STEP);
                    }
                };
                let result = match mode {
                    Mode::Install => {
                        let mut p = package.lock().unwrap_or_else(|e| e.into_inner());
                        install::install(&mut p, &folder, progress).map(|_| ())
                    }
                    Mode::Uninstall => install::uninstall(&manifest, &folder, progress),
                };
                if let Err(error) = &result {
                    install::log(&manifest, error);
                }
                let _ = sender.send(result);
                post(WM_RESULT);
            });
        if let Err(error) = job {
            install::log(&self.manifest, &error.to_string());
            self.failed(
                hwnd,
                "Не удалось запустить установку. Повторите попытку.".into(),
            );
        }
    }

    fn failed(&self, hwnd: HWND, error: String) {
        {
            let mut state = self.state.borrow_mut();
            state.exit = 1;
            state.stage = Stage::Failed(error);
        }
        self.refresh(hwnd);
        unsafe {
            SetFocus(control(hwnd, PRIMARY));
        }
    }

    fn result(&self, hwnd: HWND) {
        match self.rx.try_recv() {
            Ok(Ok(())) => {
                let wants_launch = {
                    let mut state = self.state.borrow_mut();
                    state.stage = Stage::Done;
                    state.exit = 0;
                    state.auto_launch
                };
                if wants_launch && self.mode == Mode::Install {
                    install::launch(&self.manifest, &self.folder);
                    self.close(hwnd);
                    return;
                }
                self.refresh(hwnd);
                unsafe {
                    SetFocus(control(hwnd, SECONDARY));
                }
            }
            Ok(Err(error)) => self.failed(hwnd, error),
            Err(_) => {}
        }
    }

    fn command(&self, hwnd: HWND, id: u16) {
        match id {
            PRIMARY => {
                let done = matches!(self.state.borrow().stage, Stage::Done);
                if done {
                    if self.mode == Mode::Install {
                        install::launch(&self.manifest, &self.folder);
                    }
                    self.close(hwnd);
                } else {
                    self.begin(hwnd);
                }
            }
            SECONDARY => self.close(hwnd),
            _ => {}
        }
    }

    fn close(&self, hwnd: HWND) {
        if !matches!(self.state.borrow().stage, Stage::Working(_)) {
            unsafe {
                DestroyWindow(hwnd);
            }
        }
    }

    fn set_fonts(&self, hwnd: HWND) {
        let new = Fonts::new(self.dpi.get());
        for (id, font) in [
            (HEADING, new.heading),
            (DETAIL, new.normal),
            (SUBDETAIL, new.normal),
            (120, new.normal),
            (123, new.normal),
            (124, new.normal),
            (VERSION, new.normal),
            (125, new.normal),
            (126, new.normal),
            (STATUS, new.normal),
            (LAUNCH, new.normal),
            (SECONDARY, new.normal),
            (PRIMARY, new.normal),
        ] {
            unsafe {
                SendMessageW(control(hwnd, id), WM_SETFONT, font as usize, 1);
            }
        }
        self.fonts.replace(new);
    }

    fn set_colors(&self, hwnd: HWND) {
        let new = Colors::new();
        let dark: i32 = new.dark.into();
        // Match Path's standard Windows corner without replacing the DWM frame.
        // Leave the system outline and corner policy alone in high contrast.
        let (corner, border) = if new.contrast {
            (DWMWCP_DEFAULT, DWMWA_COLOR_DEFAULT)
        } else {
            (DWMWCP_ROUND, DWMWA_COLOR_NONE)
        };
        let bar = control(hwnd, PROGRESS);
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&raw const dark).cast(),
                4,
            );
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                (&raw const corner).cast(),
                4,
            );
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                (&raw const border).cast(),
                4,
            );
            SetWindowTheme(bar, w!(""), w!(""));
            SendMessageW(bar, PBM_SETBKCOLOR, 0, new.rule as isize);
            SendMessageW(bar, PBM_SETBARCOLOR, 0, new.action as isize);
        }
        self.colors.replace(new);
        unsafe {
            RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
    }

    fn create_controls(&self, hwnd: HWND) -> bool {
        let specs = [
            (HEADING, w!("Static"), "", SS_ENDELLIPSIS | FIXED_TEXT),
            (120, w!("Static"), "Издатель", FIXED_TEXT),
            (
                123,
                w!("Static"),
                "native. (подпись не проверена)",
                FIXED_TEXT,
            ),
            (124, w!("Static"), "Версия", FIXED_TEXT),
            (VERSION, w!("Static"), "", FIXED_TEXT | SS_ENDELLIPSIS),
            (125, w!("Static"), "Источник", FIXED_TEXT),
            (126, w!("Static"), "Локальный файл (.exe)", FIXED_TEXT),
            (DETAIL, w!("Static"), "", FIXED_TEXT),
            (SUBDETAIL, w!("Static"), "", SS_NOPREFIX | SS_ENDELLIPSIS),
            (PROGRESS, PROGRESS_CLASSW, "Ход установки", PBS_SMOOTH),
            (
                STATUS,
                w!("Static"),
                "Дождитесь завершения операции",
                SS_NOPREFIX,
            ),
            (
                LAUNCH,
                w!("Button"),
                if self.previous.is_some() {
                    "Открыть после обновления"
                } else {
                    "Открыть после установки"
                },
                WS_TABSTOP | BS_AUTOCHECKBOX as u32,
            ),
            (
                SECONDARY,
                w!("Button"),
                "",
                WS_TABSTOP | BS_OWNERDRAW as u32,
            ),
            (PRIMARY, w!("Button"), "", WS_TABSTOP | BS_OWNERDRAW as u32),
        ];
        for (id, class, title, style) in specs {
            if !create_control(hwnd, id, class, title, style) {
                return false;
            }
        }
        set_text(hwnd, VERSION, &self.version());
        unsafe {
            SendMessageW(
                control(hwnd, LAUNCH),
                BM_SETCHECK,
                usize::from(self.launch_default),
                0,
            );
        }
        self.set_fonts(hwnd);
        self.set_colors(hwnd);
        self.layout(hwnd);
        self.refresh(hwnd);
        true
    }
}

fn control(hwnd: HWND, id: u16) -> HWND {
    unsafe { GetDlgItem(hwnd, i32::from(id)) }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn create_control(hwnd: HWND, id: u16, class: PCWSTR, title: &str, style: WINDOW_STYLE) -> bool {
    unsafe {
        !CreateWindowExW(
            0,
            class,
            wide(title).as_ptr(),
            WS_CHILD | style,
            0,
            0,
            0,
            0,
            hwnd,
            usize::from(id) as HMENU,
            GetModuleHandleW(null()),
            null(),
        )
        .is_null()
    }
}

fn set_text(hwnd: HWND, id: u16, text: &str) {
    unsafe {
        SetWindowTextW(control(hwnd, id), wide(text).as_ptr());
    }
}

fn show(hwnd: HWND, id: u16, visible: bool) {
    unsafe {
        ShowWindow(control(hwnd, id), if visible { SW_SHOWNA } else { SW_HIDE });
    }
}

fn place(hwnd: HWND, id: u16, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        SetWindowPos(
            control(hwnd, id),
            null_mut(),
            x,
            y,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

fn dip(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

fn client(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut r);
    }
    r
}

struct Fonts {
    normal: HFONT,
    heading: HFONT,
}

impl Fonts {
    fn new(dpi: u32) -> Self {
        let font = |points, weight| unsafe {
            CreateFontW(
                -dip(points, dpi),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                OUT_DEFAULT_PRECIS.into(),
                CLIP_DEFAULT_PRECIS.into(),
                CLEARTYPE_QUALITY.into(),
                DEFAULT_PITCH.into(),
                w!("Segoe UI"),
            )
        };
        Self {
            normal: font(14, FW_NORMAL as i32),
            heading: font(27, FW_SEMIBOLD as i32),
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.normal);
            DeleteObject(self.heading);
        }
    }
}

struct Colors {
    contrast: bool,
    dark: bool,
    paper: COLORREF,
    footer: COLORREF,
    ink: COLORREF,
    quiet: COLORREF,
    rule: COLORREF,
    edge: COLORREF,
    action: COLORREF,
    action_ink: COLORREF,
    press: COLORREF,
    paper_brush: HBRUSH,
    footer_brush: HBRUSH,
}

const fn rgb(value: u32) -> COLORREF {
    value.swap_bytes() >> 8
}

impl Colors {
    fn new() -> Self {
        let mut hc = HIGHCONTRASTW {
            cbSize: size_of::<HIGHCONTRASTW>() as u32,
            ..Default::default()
        };
        let contrast = unsafe {
            SystemParametersInfoW(SPI_GETHIGHCONTRAST, hc.cbSize, (&raw mut hc).cast(), 0)
        } != 0
            && hc.dwFlags & HCF_HIGHCONTRASTON != 0;
        let mut light = 1u32;
        let mut bytes = size_of::<u32>() as u32;
        unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
                w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                null_mut(),
                (&raw mut light).cast(),
                &mut bytes,
            );
        }
        let dark = light == 0 && !contrast;
        let system = |name| unsafe { GetSysColor(name) };
        let [
            paper,
            footer,
            ink,
            quiet,
            rule,
            edge,
            action,
            action_ink,
            press,
        ] = if contrast {
            [
                system(COLOR_WINDOW),
                system(COLOR_WINDOW),
                system(COLOR_WINDOWTEXT),
                system(COLOR_WINDOWTEXT),
                system(COLOR_WINDOWTEXT),
                system(COLOR_WINDOWTEXT),
                system(COLOR_HIGHLIGHT),
                system(COLOR_HIGHLIGHTTEXT),
                system(COLOR_HIGHLIGHT),
            ]
        } else if dark {
            [
                0x202020, 0x191919, 0xF0F0F0, 0xB8B8B8, 0x4A4A4A, 0x717171, 0xF0F0F0, 0x202020,
                0xC8C8C8,
            ]
            .map(rgb)
        } else {
            [
                0xFFFFFF, 0xF3F3F3, 0x1A1A1A, 0x555555, 0xDEDEDE, 0x818181, 0x272727, 0xFFFFFF,
                0x444444,
            ]
            .map(rgb)
        };
        Self {
            contrast,
            dark,
            paper,
            footer,
            ink,
            quiet,
            rule,
            edge,
            action,
            action_ink,
            press,
            paper_brush: unsafe { CreateSolidBrush(paper) },
            footer_brush: unsafe { CreateSolidBrush(footer) },
        }
    }
}

impl Drop for Colors {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.paper_brush);
            DeleteObject(self.footer_brush);
        }
    }
}

fn fill(hdc: HDC, area: &RECT, color: COLORREF) {
    unsafe {
        let b = CreateSolidBrush(color);
        FillRect(hdc, area, b);
        DeleteObject(b);
    }
}

fn button(ui: &Ui, draw: &DRAWITEMSTRUCT) {
    let colors = ui.colors.borrow();
    let default = draw.CtlID == u32::from(PRIMARY);
    let focus = draw.itemState & ODS_FOCUS != 0;
    let down = draw.itemState & ODS_SELECTED != 0;
    let dc = draw.hDC;
    let area = draw.rcItem;
    let color = if default {
        if down { colors.press } else { colors.action }
    } else if down {
        colors.rule
    } else {
        colors.paper
    };
    let border = if default { color } else { colors.edge };
    let text_color = if default {
        colors.action_ink
    } else {
        colors.ink
    };
    let radius = dip(9, ui.dpi.get());
    unsafe {
        FillRect(dc, &area, colors.footer_brush);
        let b = CreateSolidBrush(color);
        let pen = CreatePen(PS_SOLID, 1, border);
        let old_brush = SelectObject(dc, b);
        let old_pen = SelectObject(dc, pen);
        RoundRect(
            dc,
            area.left,
            area.top,
            area.right,
            area.bottom,
            radius,
            radius,
        );
        SelectObject(dc, old_pen);
        SelectObject(dc, old_brush);
        DeleteObject(pen);
        DeleteObject(b);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, text_color);
        let mut label = [0u16; 64];
        let length = GetWindowTextW(draw.hwndItem, label.as_mut_ptr(), label.len() as i32);
        let font = ui.fonts.borrow().normal;
        let old_font = SelectObject(dc, font);
        let mut text = area;
        DrawTextW(
            dc,
            label.as_mut_ptr(),
            length,
            &mut text,
            DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_NOPREFIX,
        );
        SelectObject(dc, old_font);
        if focus {
            let inset = dip(4, ui.dpi.get());
            let ring = RECT {
                left: area.left + inset,
                top: area.top + inset,
                right: area.right - inset,
                bottom: area.bottom - inset,
            };
            SetBkColor(dc, color);
            DrawFocusRect(dc, &ring);
        }
    }
}

fn paint(ui: &Ui, hwnd: HWND) {
    let colors = ui.colors.borrow();
    let dpi = ui.dpi.get();
    let size = client(hwnd);
    let mut ps = PAINTSTRUCT::default();
    unsafe {
        let dc = BeginPaint(hwnd, &mut ps);
        FillRect(dc, &size, colors.paper_brush);
        let top = size.bottom - dip(FOOTER, dpi);
        let footer = RECT { top, ..size };
        FillRect(dc, &footer, colors.footer_brush);
        fill(
            dc,
            &RECT {
                bottom: top + 1,
                ..footer
            },
            colors.rule,
        );
        crate::mark::draw(
            dc,
            &ui.manifest.id,
            size.right - dip(79, dpi),
            dip(17, dpi),
            dip(52, dpi),
            colors.ink,
            colors.paper,
        );
        EndPaint(hwnd, &ps);
    }
}

// Read via a shared borrow. Synchronous Win32 calls may produce other window messages;
// no State borrow spans a Win32 call that can trigger another mutable borrow.
unsafe extern "system" fn window_proc(hwnd: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_NCCREATE {
        let create = unsafe { &*(l as *const CREATESTRUCTW) };
        unsafe {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
        }
    }
    let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const Ui;
    if pointer.is_null() {
        return unsafe { DefWindowProcW(hwnd, message, w, l) };
    }
    let ui = unsafe { &*pointer };
    match message {
        WM_CREATE => {
            ui.dpi.set(unsafe { GetDpiForWindow(hwnd) }.max(96));
            if ui.create_controls(hwnd) { 0 } else { -1 }
        }
        WM_PAINT => {
            paint(ui, hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_NOTIFY if l != 0 && w == usize::from(LAUNCH) => {
            let hdr = unsafe { &*(l as *const NMHDR) };
            if hdr.code == NM_CUSTOMDRAW && hdr.hwndFrom == control(hwnd, LAUNCH) {
                return launch::draw(ui, unsafe { &*(l as *const NMCUSTOMDRAW) });
            }
            unsafe { DefWindowProcW(hwnd, message, w, l) }
        }
        WM_DRAWITEM => {
            let item = unsafe { &*(l as *const DRAWITEMSTRUCT) };
            if matches!(item.CtlID as u16, PRIMARY | SECONDARY) {
                button(ui, item);
                1
            } else {
                0
            }
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let id = unsafe { GetDlgCtrlID(l as HWND) } as u16;
            let p = ui.colors.borrow();
            let footer = matches!(id, LAUNCH | STATUS);
            let ink = if matches!(id, 120 | 124 | 125 | SUBDETAIL | STATUS) {
                p.quiet
            } else {
                p.ink
            };
            unsafe {
                SetTextColor(w as HDC, ink);
                SetBkColor(w as HDC, if footer { p.footer } else { p.paper });
            }
            (if footer {
                p.footer_brush
            } else {
                p.paper_brush
            }) as isize
        }
        WM_SIZE => {
            ui.layout(hwnd);
            0
        }
        WM_DPICHANGED => {
            ui.dpi.set((w as u16 as u32).max(96));
            let bounds = unsafe { &*(l as *const RECT) };
            unsafe {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    bounds.left,
                    bounds.top,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
            ui.set_fonts(hwnd);
            ui.layout(hwnd);
            unsafe {
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_SYSCOLORCHANGE => {
            ui.set_colors(hwnd);
            0
        }
        WM_COMMAND if (w >> 16) as u16 == BN_CLICKED as u16 => {
            ui.command(hwnd, w as u16);
            0
        }
        WM_CLOSE => {
            ui.close(hwnd);
            0
        }
        WM_DESTROY => {
            unsafe {
                PostQuitMessage(ui.state.borrow().exit);
            }
            0
        }
        WM_STEP => {
            let pending = ui
                .latest_step
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(step) = pending
                && matches!(ui.state.borrow().stage, Stage::Working(_))
            {
                let copying = matches!(step, Step::Copying(_));
                let same =
                    matches!(ui.state.borrow().stage, Stage::Working(Step::Copying(_))) && copying;
                if same {
                    let Step::Copying(share) = step else {
                        unreachable!()
                    };
                    let share = (share.clamp(0., 1.) * 100.).round() as usize;
                    ui.state.borrow_mut().stage = Stage::Working(step);
                    set_text(hwnd, DETAIL, &format!("Копируем файлы · {share}%"));
                    ui.update_progress(hwnd, Some(share));
                } else {
                    ui.state.borrow_mut().stage = Stage::Working(step);
                    ui.refresh(hwnd);
                }
            }
            0
        }
        WM_RESULT => {
            ui.result(hwnd);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, message, w, l) },
    }
}

fn system_icon(h: HINSTANCE, size: i32) -> HICON {
    let icon = unsafe { LoadImageW(h, 1usize as PCWSTR, IMAGE_ICON, size, size, LR_SHARED) };
    if icon.is_null() {
        unsafe { LoadIconW(null_mut(), IDI_APPLICATION) }
    } else {
        icon
    }
}

fn position(hwnd: HWND, dpi: u32) {
    unsafe {
        let mut point = POINT::default();
        GetCursorPos(&mut point);
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let screen = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(screen, &mut monitor);
        let area = monitor.rcWork;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: dip(WIDTH, dpi),
            bottom: dip(HEIGHT, dpi),
        };
        AdjustWindowRectExForDpi(&mut rect, STYLE, 0, 0, dpi);
        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let x = area.left + ((area.right - area.left - width) / 2).max(0);
        let y = area.top + ((area.bottom - area.top - height) / 2).max(0);
        SetWindowPos(
            hwnd,
            null_mut(),
            x,
            y,
            width,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        // Moving to the cursor monitor may change per-monitor dpi. WM_DPICHANGED adjusts
        // controls and the top-level window to Win32's recommended bounds.
    }
}

pub fn damaged_package() {
    unsafe {
        MessageBoxW(
            null_mut(),
            w!("Файл установки повреждён. Скачайте его заново."),
            w!("native. / Установка"),
            MB_OK | MB_ICONERROR,
        );
    }
}

/// 0 when completed or dismissed before making changes; 1 for a visible failure.
pub fn run(mode: Mode, package: Package, folder: PathBuf, launch_default: bool) -> i32 {
    let (tx, rx) = mpsc::channel();
    let manifest = package.manifest.clone();
    let previous = install::installed_version(&manifest);
    let verb = if mode == Mode::Uninstall {
        "Удаление"
    } else if previous.is_some() {
        "Обновление"
    } else {
        "Установка"
    };
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    let ui = Box::new(Ui {
        title: wide(&format!("native. / {verb} {}", manifest.name)),
        mode,
        manifest,
        folder,
        previous,
        package: Arc::new(Mutex::new(package)),
        state: RefCell::new(State {
            stage: Stage::Ready,
            auto_launch: false,
            exit: 0,
        }),
        latest_step: Arc::new(Mutex::new(None)),
        tx,
        rx,
        dpi: Cell::new(dpi),
        colors: RefCell::new(Colors::new()),
        fonts: RefCell::new(Fonts::new(dpi)),
        launch_default,
    });
    let class = w!("NativeSetupConfirmation");
    let handle = unsafe { GetModuleHandleW(null()) };
    let cc = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_PROGRESS_CLASS,
    };
    let window = unsafe {
        InitCommonControlsEx(&cc);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            hInstance: handle,
            lpfnWndProc: Some(window_proc),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: system_icon(handle, dip(32, dpi)),
            hIconSm: system_icon(handle, dip(16, dpi)),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return 1;
        }
        CreateWindowExW(
            0,
            class,
            ui.title.as_ptr(),
            STYLE,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            handle,
            (&raw const *ui).cast(),
        )
    };
    if window.is_null() {
        return 1;
    }
    position(window, ui.dpi.get());
    unsafe {
        ShowWindow(window, SW_SHOWNORMAL);
        SetFocus(control(window, PRIMARY));
        let mut msg = MSG::default();
        loop {
            let next = GetMessageW(&mut msg, null_mut(), 0, 0);
            if next <= 0 {
                if IsWindow(window) != 0 {
                    DestroyWindow(window);
                }
                return if next == 0 { msg.wParam as i32 } else { 1 };
            }
            if msg.message == WM_KEYDOWN && (msg.hwnd == window || IsChild(window, msg.hwnd) != 0) {
                match msg.wParam as u16 {
                    VK_ESCAPE => {
                        ui.command(window, SECONDARY);
                        continue;
                    }
                    VK_RETURN => {
                        let id = GetDlgCtrlID(GetFocus()) as u16;
                        if matches!(id, LAUNCH | PRIMARY | SECONDARY) {
                            if id == LAUNCH {
                                SendMessageW(control(window, LAUNCH), BM_CLICK, 0, 0);
                            } else {
                                ui.command(window, id);
                            }
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            if IsDialogMessageW(window, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
