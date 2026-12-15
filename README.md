<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/sdk-dark.svg">
  <img src="media/sdk-light.svg" alt="native. / sdk" width="100%">
</picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="media/logo-dark.svg"><img src="media/logo-light.svg" width="24" height="24" alt=""></picture> Общий набор Rust-библиотек для утилит native. Он нужен, чтобы решать повторяющиеся задачи один раз и быстрее доводить новое приложение до рабочего состояния.

В разработке · [Проверки SDK](docs/verification.md) · [Предложить сценарий](https://github.com/native-rs/sdk/issues/new)

## Библиотеки

| Crate | Ответственность | Целевые приложения и модули |
| --- | --- | --- |
| `native-config` | Совместимое хранение JSON, атомарная замена, версии схем и резервный файл при миграции | Срез, Path |
| `native-diagnostics` | Структурированные локальные журналы фиксированного объёма | Срез |
| `native-ui` | Токены Design, роли и состояния контролов, таблица значков команд, набор GPUI-компонентов (`gpui`), Inter с опциональной упаковкой шрифтов | Path, Pack |
| `native-contracts` | Локальный каталог, доступные действия, команды, проверка ответов и совместимость версий | Bridge, Run, Hub, Pack, Path, Clip, Срез |
| `native-release` | Подписанный каталог, выбор выпуска и проверка размера и SHA-256 | Hub, встроенные обновляторы |
| `native-fs` | Пакетное перечисление, точные имена, сортировка, фильтр, безопасное копирование и переименование | Path, Flow, Pack |

## Интерфейс

`native-ui` 1.0.0 собран из Design `1.0.0` ([`native-rs/design`](https://github.com/native-rs/design)): токены и значки копируются из него при сборке, версия доступна как `native_ui::DESIGN_RELEASE` и проверяется тестом. GPUI закреплён на `=0.3.0`.

| Что | Версия |
| --- | --- |
| Design | `1.0.0` (`tokens/native-ui.v2.json`, поле `release`) |
| `native-ui` | `1.0.0` |
| `gpui`, `gpui_platform` | `=0.3.0` |
| Rust | `1.100.1` |

### Основа без GPUI

Без feature `gpui` crate не зависит от GPUI. Программа со своей отрисовкой (Path, Срез) берёт отсюда всё, что определяет вид:

```rust
use native_ui::{Control, Fill, Icon, Interaction, Profile};

let profile = Profile::from_stored(&stored); // тема, акцент, плотность, материал
let theme = profile.theme(system_is_dark);                 // цвета, размеры, типографика, движение
let paint = theme.paint(Control::Row, Interaction { selected: true, ..Default::default() });
match paint.fill {                                         // заливка, текст, рамка, кольцо фокуса
    Fill::Clear => {}
    Fill::Solid(color) => { /* color.r, color.g, color.b */ }
    Fill::Wash { tint, opacity } => { /* полупрозрачная заливка поверх любой поверхности */ }
}
let svg: &[u8] = Icon::Settings.svg();                     // Fluent SVG, красится через currentColor
let (tint, opacity) = theme.frame();                       // подложка окна с учётом материала
```

`Profile::from_stored()` читает старую тему из одной строки и восстанавливает только неизвестные поля значениями по умолчанию. Для строгой проверки перед сохранением используйте `Profile::parse()`. Сохраняйте профиль через `Profile::stored()`.

В текущей ветке `native_ui::desktop` содержит размеры окон и панелей в DIP из [Design](https://github.com/native-rs/design/blob/main/tokens/desktop.v1.json). Константы генерируются при сборке и доступны без GPUI. Для этой возможности используйте ревизию SDK с модулем desktop. Значки файлов, папок и дисков программа запрашивает у Windows Shell.

### Готовые компоненты

С feature `gpui` модуль `gpui_kit` даёт каталог Design: `Frame`, `CommandBar`, `Navigation`, `Tabs`, `List`, `Menu`, `SettingsPage`, `TextField`, `Button`, `IconButton`, `Switch`, `Slider`, `Dialog`, `Progress`, `ProgressRow`, `Banner`, `Loading`, `Empty`. `List::tiles(true)` показывает те же элементы сеткой плиток с тем же выбором, меню и клавишами; `Dialog::action` добавляет в диалог дополнительные действия. Программа передаёт данные, подписи и обработчики. Оформление, состояния, фокус, Tab и стрелки, Enter, пробел и Escape обеспечивает SDK. У элементов с `on_click` GPUI сам вызывает обработчик по Enter и пробелу; повторный вызов из `on_key_down` выполнит действие дважды.

`NativeTheme::set_profile(profile, cx)` меняет тему, акцент, плотность и материал во всех окнах во время работы. При `ThemeMode::System` окно само следует за темой Windows.

### Новый компонент

```toml
[dependencies]
native-ui = { git = "https://github.com/native-rs/sdk", tag = "native-ui-v1.0.0", features = ["gpui"] }
gpui = "=0.3.0"
gpui_platform = "=0.3.0"
```

Файл [`examples/template.rs`](crates/native-ui/examples/template.rs) — готовый `src/main.rs`: окно с поиском, списком и командой. Два полных примера на том же API:

```sh
cargo run -p native-ui --features gpui --example template
cargo run -p native-ui --features gpui --example browse   # поиск, список, меню, настройки
cargo run -p native-ui --features gpui --example queue    # очередь, прогресс, подтверждение, ошибка
```

Примеры запускаются на Windows. CI на Windows открывает `browse` и `queue`, управляет ими с клавиатуры и мышью и сохраняет снимки в артефакт `native-ui-examples`. F2 в примерах переключает тему, переменная `NATIVE_PROFILE` задаёт профиль, например `theme=dark;accent=green;density=compact`.

### Своя отрисовка

Таблица, график или холст рисуются программой внутри `custom`, с той же темой и значками:

```rust
use native_ui::gpui_kit::{custom, gpui_rgb};

custom(|bounds, theme, window, _cx| {
    window.paint_quad(gpui::fill(bounds, gpui_rgb(theme.colors.paper)));
    // линии — theme.colors.rule, текст — theme.colors.ink, размеры — theme.metrics
})
```

Элемент встаёт в `Frame::content` рядом с готовыми компонентами. Состояния своих строк и ячеек берутся из `theme.paint(Control::Row, interaction)`, чтобы выбор и наведение совпадали со списком SDK.

### Перенос существующего экрана

1. Подключите `native-ui` той же версией, что выше; свою копию SDK и локальные таблицы цветов удалите в конце.
2. При запуске вызовите `init(profile, cx)` с профилем из общих настроек и откройте окно через `open_window`. Смену темы передавайте в `NativeTheme::set_profile`.
3. Корень экрана замените на `Frame`: заголовок, поле адреса или поиска, боковая панель, панель команд, содержимое, строка состояния.
4. Обычные элементы замените готовыми: строки на `List`, меню на `Menu`, настройки на `SettingsPage`, подтверждения на `Dialog`, ожидание, пусто и ошибку на `Loading`, `Empty` и `Banner`. Данные и обработчики остаются в программе.
5. Специальные части оставьте своими и нарисуйте через `custom` или, без GPUI, через `Theme::paint` и `Icon::svg`.
6. После переноса в экране не должно остаться своих цветов, размеров и копий контролов. Если обычному элементу их не хватает, это пробел SDK: заведите issue, а не локальную правку.

Что переименовано по сравнению с 0.1: `native_ui::Button` (роль) стал `ButtonKind`, `gpui_kit::Button` — готовая кнопка; `Icon::code_point()` убран, `Icon::glyph()` остался у кнопок окна; модуль `adapters/native-desktop` заменён `gpui_kit` (`InputState`, `TextField`, `List`, `Frame`).

## Подключение

Каждое приложение выбирает нужные crate. Для зависимостей между репозиториями закрепляйте проверенный commit SDK и сохраняйте `Cargo.lock`. Во время совместной разработки Cargo может использовать рабочую копию SDK через `path`. Доступ к приватному SDK нужен сборочному окружению. Установленный EXE в доступе к репозиторию не нуждается.

Начните со сборки и проверок.

```sh
cargo test --workspace --all-features --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

Схемы, токены и часть файловых примитивов тестируются переносимо. Windows-поведение проверяется отдельно. `native-fs` выполняет блокирующий I/O и рассчитан на вызов из рабочего потока. Транспорт, хранилища пользовательского содержимого, проверка платформенного издателя установщика и исполнение действий разделены между runtime, Bridge, Windows-адаптерами и приложениями.

## В составе native.

[Bridge](https://github.com/native-rs/bridge) · [Benchmarks](https://github.com/native-rs/benchmarks)

[Весь каталог](https://github.com/native-rs#компоненты)

[Локальный каталог и действия приложений](docs/runtime.md)

## Core · общие настройки

Hub сохраняет пользовательский профиль в `%LOCALAPPDATA%\native\core\settings.v1.json`. Клиенты читают его независимо от Hub и Bridge. Если файла нет, формат неизвестен или связь отключена для самого приложения, клиент получает системную тему и включённые уведомления. Явная локальная тема приложения имеет приоритет.

```rust
use native_contracts::core;
let preferences = core::preferences("native.flow");
let dark = preferences.theme.dark(system_is_dark);
```

Перечитывайте настройки в фоновом потоке, обновляйте интерфейс при изменении результата. Не выполняйте файловые операции при отрисовке каждой строки. Параметр `notifications` касается только необязательных сообщений. Ошибки, подтверждения и сообщения о потере данных показываются всегда.

Единственный редактор профиля — Hub. Для чтения с диагностикой используйте `Catalog::read_core`. Для сохранения изменённой копии используйте `Catalog::write_core` с исходным снимком. При конфликте перечитайте состояние. Запись идёт через временный файл в том же каталоге. Версия формата и набор полей проверяются до замены.

`Settings::bind` принимает ID из каталога и одну физическую клавишу A–Z или 0–9 для сочетания Ctrl+Alt. Дубликаты отклоняются. Регистрацией сочетаний у Windows занимается Hub. Пути программ и параметры команд в профиле не хранятся. Автозапуск управляется отдельно, через Windows.

### Окна Windows

Контракт открытия архивов принимает ZIP, TAR, TAR.GZ, TGZ, 7z и RAR. Создание RAR не поддерживается.


## native-setup

Один установщик для всех приложений native.: окно в общей визуальной системе, без страниц мастера. Он ставит приложение для текущего пользователя, при обновлении сам закрывает работающее приложение и запускает его снова, пишет запись в «Установленные приложения» и ярлык в меню «Пуск».

```
native-setup pack --manifest app.json --payload папка --out App-Setup.exe
App-Setup.exe [/silent] [/launch] [/dir=папка]
Uninstall.exe [/silent]
```

`/silent` ставит без окна и возвращает 0 при успехе: так Hub обновляет приложения. Поля `app.json` описаны в `crates/native-setup/src/lib.rs`.
