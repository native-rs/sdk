<p align="center">
  <a href="media/showcase.webp">
    <picture>
      <source media="(prefers-reduced-motion: no-preference)" srcset="media/showcase.webp" type="image/webp">
      <img src="media/showcase.png" alt="SDK · Общая основа для утилит native." width="1160">
    </picture>
  </a>
</p>

<h1 align="center">SDK · Общая основа для утилит native.</h1>

<p align="center">
  Общий набор Rust-библиотек для утилит native. Он нужен, чтобы решать повторяющиеся задачи один раз и быстрее доводить новое приложение до рабочего состояния.
</p>

<p align="center">
  <a href="https://github.com/native-rs/sdk/issues/new"><img src="media/cta-1.png" width="192" height="39" alt="Предложить сценарий"></a>
  <a href="https://github.com/native-rs#компоненты"><img src="media/cta-2.png" width="152" height="39" alt="Все компоненты"></a>
</p>

<p align="center">
  <img src="media/status-1.png" width="80" height="27" alt="Windows">
  <img src="media/status-2.png" width="108" height="27" alt="В разработке">
</p>

<p align="center">
  <a href="#что-готовим">Что готовим</a> · <a href="#пример">Сценарий</a> · <a href="media/showcase.webp">Открыть анимацию</a> · <a href="media/logo.png">Логотип</a>
</p>

> Готовится первый выпуск.

## Что готовим

<table>
  <tr><td width="33%" valign="top"><strong>Переиспользовать проверенное</strong><br>Собирать общие механизмы в одном месте и подключать их из приложений.</td><td width="33%" valign="top"><strong>Держать поведение предсказуемым</strong><br>Развивать повторяющиеся части так, чтобы привычные действия в утилитах ощущались одинаково.</td><td width="33%" valign="top"><strong>Оставлять приложения небольшими</strong><br>Подключать нужные части библиотеки под конкретную утилиту.</td></tr>
</table>

## Пример

**Общий сценарий у разных утилит.** Переиспользовать общие механизмы в разных приложениях и сохранить одно и то же поведение, когда человек выполняет знакомое действие.

## В составе native.

[Bridge](https://github.com/native-rs/bridge) · [Benchmarks](https://github.com/native-rs/benchmarks)

[Весь каталог](https://github.com/native-rs#компоненты)
