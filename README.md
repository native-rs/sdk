<picture>
  <source media="(prefers-color-scheme: dark)" srcset="media/sdk-dark.svg">
  <img src="media/sdk-light.svg" alt="SDK — общие библиотеки для утилит" width="100%">
</picture>

<picture><source media="(prefers-color-scheme: dark)" srcset="media/logo-dark.svg"><img src="media/logo-light.svg" width="24" height="24" alt=""></picture> Общий набор Rust-библиотек для утилит native. Он нужен, чтобы решать повторяющиеся задачи один раз и быстрее доводить новое приложение до рабочего состояния.

В разработке · [Проверки SDK](docs/verification.md) · [Предложить сценарий](https://github.com/native-rs/sdk/issues/new)

## Библиотеки

| Crate | Ответственность | Первый потребитель |
| --- | --- | --- |
| `native-config` | Совместимое хранение JSON, атомарная замена, версии схем и резервный файл при миграции | Срез, Path |
| `native-diagnostics` | Структурированные локальные журналы фиксированного объёма | Срез |
| `native-ui` | Токены Design, роли и состояния контролов, Inter с опциональной упаковкой шрифтов | Срез, Setup, Path |
| `native-contracts` | Типизированные действия, ограниченные кадры локального протокола и совместимость версий | Bridge, Run, Hub |
| `native-release` | Подписанный каталог, выбор выпуска и проверка размера и SHA-256 | Hub, встроенные обновляторы |
| `native-fs` | Пакетное перечисление, точные имена, сортировка, фильтр, безопасное копирование и переименование | Path, Flow |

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
