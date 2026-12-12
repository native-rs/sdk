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
| `native-contracts` | Типизированные действия, ограниченные кадры локального протокола и совместимость версий | Bridge, Run, Hub |
| `native-release` | Подписанный каталог, выбор выпуска и проверка размера и SHA-256 | Hub, встроенные обновляторы |
| `native-fs` | Пакетное перечисление, точные имена, сортировка, фильтр, безопасное копирование и переименование | Path, Flow |

## Интерфейс

`native-ui` собирает темы `Theme::LIGHT` и `Theme::DARK` из копии токенов [`native-rs/design`](https://github.com/native-rs/design) во время сборки. С feature `gpui` доступен `gpui_kit`: окно, заголовок, боковая панель, панель команд, строка состояния, кнопки, поле, переключатель, пункт навигации, вкладка, строка списка и настроек, индикатор прогресса. Каждый элемент возвращает обычный `Div`, обработчики и идентификаторы добавляет приложение.

Значки команд берутся из системного шрифта `Segoe Fluent Icons` через `native_ui::Icon`. По спецификации значки файлов, папок и дисков приложение должно запрашивать у Windows Shell. Это обязанность приложения.

```sh
cargo run -p native-ui --features gpui --example showcase
```

Пример запускается только на Windows 11. Сборку `gpui_kit` проверяет CI на Windows и Linux, на Windows дополнительно открывается демонстрационное окно. Артефакт `native-ui-showcase` содержит снимки в обеих темах. Переключение проверяется клавишами Tab и Enter.

## Подключение

Каждое приложение выбирает нужные crate. Для зависимостей между репозиториями закрепляйте проверенный commit SDK и сохраняйте `Cargo.lock`. Во время совместной разработки Cargo может использовать рабочую копию SDK через `path`. Доступ к приватному SDK нужен сборочному окружению. Установленный EXE в доступе к репозиторию не нуждается.

Начните со сборки и проверок.

```sh
cargo test --workspace --all-features --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
```

Схемы, токены и часть файловых примитивов тестируются переносимо. Windows-поведение проверяется отдельно. `native-fs` выполняет блокирующий I/O и рассчитан на вызов из рабочего потока. Транспорт, хранилища пользовательского содержимого, проверка платформенного издателя установщика и исполнение действий принадлежат Bridge, Windows-адаптерам и приложениям.

## В составе native.

[Bridge](https://github.com/native-rs/bridge) · [Benchmarks](https://github.com/native-rs/benchmarks)

[Весь каталог](https://github.com/native-rs#компоненты)
