<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/sdk-dark.svg">
  <img src="media/sdk-light.svg" alt="native. / sdk" width="100%">
</picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="media/logo-dark.svg"><img src="media/logo-light.svg" width="24" height="24" alt=""></picture> Общий набор Rust-библиотек для утилит native. Он нужен, чтобы решать повторяющиеся задачи один раз и быстрее доводить новое приложение до рабочего состояния.

Rust-библиотеки и инструменты для разработчиков, не отдельное приложение для установки. · [Проверки SDK](docs/verification.md) · [Предложить сценарий](https://github.com/native-rs/sdk/issues/new)

## Библиотеки

| Crate | Ответственность | Целевые приложения и модули |
| --- | --- | --- |
| `native-config` | Совместимое хранение JSON, атомарная замена, версии схем и резервный файл при миграции | Срез, Path |
| `native-diagnostics` | Структурированные локальные журналы фиксированного объёма | Срез |
| `native-ui` | Токены Design, роли и состояния контролов, таблица значков команд, набор GPUI-компонентов (`gpui`), Inter с опциональной упаковкой шрифтов | Path, Pack |
| `native-contracts` | Локальный каталог, доступные действия, команды, проверка ответов и совместимость версий | Bridge, Run, Hub, Pack, Path, Clip, Срез |
| `native-release` | Подписанный каталог, выбор выпуска и проверка размера и SHA-256 | Hub, встроенные обновляторы |
| `native-fs` | Пакетное перечисление, точные имена, сортировка, фильтр, безопасное копирование и переименование | Path, Flow, Pack |
| `native-setup` | Сборка установщика и удаление приложений текущего пользователя | Компоненты, использующие установщик native. |
| `native-window-chrome` | Запрос внешнего контура окна через DWM | Установщик, приложения и Bridge |

## Интерфейс

У токенов Design два номера: `release` обозначает выпуск, `revision` — ревизию набора. Они не обязаны совпадать ни друг с другом, ни с версией приложения. [Исходный JSON](https://github.com/native-rs/design/blob/main/tokens/native-ui.v2.json), [копия в SDK](crates/native-ui/tokens/native-ui.v2.json) и [её происхождение](crates/native-ui/tokens/SOURCE). Сборка читает файлы из репозитория SDK, а не скачивает последнюю версию Design.

| Что | Значение для примера ниже |
| --- | --- |
| Design | выпуск `1.0.0`, ревизия `2.11.0` (`native_ui::DESIGN_RELEASE`, `native_ui::DESIGN_REVISION`) |
| `native-ui` | версия crate `1.0.0` |
| GPUI | `gpui`, `gpui_platform`: `=0.3.0` |
| Rust | минимум `1.100` по [Cargo.toml](Cargo.toml); в CI — `1.100.1` |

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

У каждого приложения свой акцент из Design: `Profile::from_stored_for(&stored, "pack")` берёт цвет, выбранный человеком для этого приложения (строка `accent.pack=` общего профиля), иначе `Accent::of_app("pack")`. `Profile::with_app_accent(&stored, "pack", Some(accent))` записывает выбор, `None` возвращает цвет приложения. Выбранная строка (`colors.selected`) получает тон акцента.

В текущей ветке `native_ui::desktop` содержит размеры окон и панелей в DIP из [Design](https://github.com/native-rs/design/blob/main/tokens/desktop.v1.json). Константы генерируются при сборке и доступны без GPUI. Для этой возможности используйте ревизию SDK с модулем desktop. Значки файлов, папок и дисков программа запрашивает у Windows Shell.

### Готовые компоненты

С feature `gpui` модуль `gpui_kit` даёт каталог Design: `Frame`, `CommandBar`, `Navigation`, `Tabs`, `List`, `Menu`, `SettingsPage`, `TextField`, `Button`, `IconButton`, `Switch`, `Slider`, `Select`, `Checkbox`, `ColorWheel`, `AccentPicker`, `Dialog`, `Progress`, `ProgressRow`, `Banner`, `Loading`, `Empty`. `List::tiles(true)` показывает те же элементы сеткой плиток с тем же выбором, меню и клавишами; `Dialog::action` добавляет в диалог дополнительные действия. `file_mark(FileKind::of(имя, папка), размер)` рисует цветной знак типа файла там, где значка Windows нет: внутри архива или для имени из буфера обмена. Программа передаёт данные, подписи и обработчики. Оформление, состояния, фокус, Tab и стрелки, Enter, пробел и Escape обеспечивает SDK. У элементов с `on_click` GPUI сам вызывает обработчик по Enter и пробелу; повторный вызов из `on_key_down` выполнит действие дважды.

`AccentPicker` — выбор акцента: круг (`ColorWheel`: тон по углу, насыщенность от центра), образец кнопки и выбранной строки, возврат к цвету приложения. Яркость не выбирается: `Accent::Custom` сам подгоняет цвет под тему.

`NativeTheme::set_profile(profile, cx)` меняет тему, акцент, плотность и материал во всех окнах во время работы. При `ThemeMode::System` окно само следует за темой Windows.

### Новый компонент

```toml
[dependencies]
native-ui = { git = "https://github.com/native-rs/sdk", rev = "17264b9c326118dcb0dca2929bedc2062409e262", features = ["gpui"] }
gpui = "=0.3.0"
gpui_platform = "=0.3.0"
```

Эта [ревизия SDK](https://github.com/native-rs/sdk/commit/17264b9c326118dcb0dca2929bedc2062409e262) ([проверка чистого Windows-проекта](https://github.com/native-rs/sdk/actions/runs/50983422820)) содержит `desktop` и оба файла токенов. Тег `native-ui-v1.0.0` старше: одноимённая версия crate не означает наличия этого API.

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

Каждое приложение выбирает нужные crate. Для зависимостей между репозиториями закрепляйте проверенный commit SDK и сохраняйте `Cargo.lock`. Во время совместной разработки Cargo может использовать рабочую копию SDK через `path`. Репозиторий SDK открыт: для чтения исходников токен не требуется. Установленный EXE не обращается к GitHub за библиотеками SDK.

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

Акцент каждого приложения лежит рядом, в `look.v1.txt`, строками `accent.<приложение>=`. Этот файл меняют и Hub, и само приложение, поэтому он отделён от `settings.v1.json` с единственным писателем и читается через `native-ui`:

```rust
let profile = Profile::from_stored_for(&native_ui::look(), "pack");
native_ui::edit_look(|text| Profile::with_app_accent(text, "pack", Some(accent)))?;
```

Файл, который не удалось прочитать, `edit_look` не заменяет.

```rust
use native_contracts::core;
let preferences = core::preferences("native.flow");
let dark = preferences.theme.dark(system_is_dark);
```

Перечитывайте настройки в фоновом потоке, обновляйте интерфейс при изменении результата. Не выполняйте файловые операции при отрисовке каждой строки. Параметр `notifications` касается только необязательных сообщений. Ошибки, подтверждения и сообщения о потере данных показываются всегда.

Единственный редактор профиля — Hub. Для чтения с диагностикой используйте `Catalog::read_core`. Для сохранения изменённой копии используйте `Catalog::write_core` с исходным снимком. При конфликте перечитайте состояние. Запись идёт через временный файл в том же каталоге. Версия формата и набор полей проверяются до замены.

`Settings::bind` принимает ID из каталога и одну физическую клавишу A–Z или 0–9 для сочетания Ctrl+Alt. Дубликаты отклоняются. Регистрацией сочетаний у Windows занимается Hub. Пути программ и параметры команд в профиле не хранятся. Автозапуск управляется отдельно, через Windows.

### Архивы

Контракт открытия архивов принимает ZIP, TAR, TAR.GZ, TGZ, 7z и RAR. Создание RAR не поддерживается.


## native-setup

Один установщик для приложений native.: компактное окно Win32 без WebView, GPUI и страниц мастера. Оно показывает название, версию или переход версий, источник и ход установки. Метка «подпись не проверена» означает именно это: SHA-256 внутри пакета проверяет целостность, но не подтверждает издателя. Приложение устанавливается для текущего пользователя, появляется в «Установленных приложениях» и в меню «Пуск».

```
native-setup pack --manifest app.json --payload папка --out App-Setup.exe
App-Setup.exe [/silent] [/launch] [/dir=папка]
Uninstall.exe [/silent]
```

- Обычное окно ничего не меняет до подтверждения. Выбор «Открыть после установки» выключен по умолчанию. Явный аргумент `/launch` включает его; при выключенном выборе после успеха можно открыть приложение отдельной кнопкой.
- `/silent` (также `/verysilent` и `/S`) не открывает окно и возвращает 0 при успехе: так Hub обновляет приложения. Сохраняется прежнее поведение: приложение, работавшее до тихого обновления, запускается снова. `/launch` запускает его и после новой тихой установки.
- В открытом окне ещё можно отказаться до нажатия «Установить» или «Обновить». После старта мастер ждёт ответа существующего движка, не обещая откат прерванной записи. Красивый индикатор не заменяет проверку успешного результата.
- Этот выпуск окна не переключает ассоциации от лица пользователя. Для совместимого Path установку и настройки переключения папок/диалогов можно выполнить отдельно. Инсталлятор по-прежнему исполняет действия из рецепта приложения: `Command.optional` означает «продолжить при ошибке», а не согласие пользователя.
- Поля `app.json` и прежний формат пакета описаны в `crates/native-setup/src/lib.rs`. При интеграции сначала обновите pin SDK в тестовой ветке приложения, затем упакуйте его обычной командой. Для Path это `tools/package-preview.ps1`; прежние ARP, AppUserModelID и `keep` должны остаться прежними.

Проверка Windows: после `cargo build -p native-setup --locked` и сборки примера `cargo build -p native-ui --features gpui --example template --locked` запустите `scripts/check-setup.ps1` в отдельном тестовом профиле. Скрипт проверяет подтверждение/отмену, реальную ошибку диска и повтор, запуск только после выбора, обычное и тихое обновление, сохранение настроек и удаление. Для исполнения локально задайте `RUNNER_TEMP` на отдельную временную папку.

[Общий DWM-контур окна: правила и подключение](docs/window-chrome.md).
