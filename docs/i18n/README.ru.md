<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <a href="README.zh-CN.md">🇨🇳 简体中文</a> |
  <a href="README.zh-TW.md">🇹🇼 繁體中文</a> |
  <a href="README.ja.md">🇯🇵 日本語</a> |
  <a href="README.ko.md">🇰🇷 한국어</a> |
  <a href="README.es.md">🇪🇸 Español</a> |
  <a href="README.fr.md">🇫🇷 Français</a> |
  <a href="README.de.md">🇩🇪 Deutsch</a> |
  <a href="README.pt-BR.md">🇧🇷 Português (Brasil)</a> |
  <strong>🇷🇺 Русский</strong>
</p>

<p align="center">
  <img src="../../assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>Ваша музыка в вашем терминале.</strong><br>
  Музыкальный помощник для терминала Linux, написанный на Rust с использованием Ratatui.
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="Последний выпуск">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Стабильная версия Rust">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="Лицензия MIT">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="Звёзды на GitHub">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">Скачать</a> ·
  <a href="#%D1%83%D1%81%D1%82%D0%B0%D0%BD%D0%BE%D0%B2%D0%BA%D0%B0">Установить</a> ·
  <a href="#%D0%B1%D1%8B%D1%81%D1%82%D1%80%D1%8B%D0%B9-%D1%81%D1%82%D0%B0%D1%80%D1%82">Быстрый старт</a> ·
  <a href="#%D1%80%D0%B5%D0%B6%D0%B8%D0%BC%D1%8B-%D0%BF%D0%BB%D0%B5%D0%B5%D1%80%D0%B0">Режимы плеера</a> ·
  <a href="#%D0%B4%D0%BE%D0%BA%D1%83%D0%BC%D0%B5%D0%BD%D1%82%D0%B0%D1%86%D0%B8%D1%8F">Документация</a>
</p>

## 〢 🌿 Обзор

Spotty TUI позволяет управлять Spotify и другими плеерами с поддержкой **MPRIS** из терминала Linux. Смотрите, что сейчас играет, управляйте воспроизведением и переключайте плееры с клавиатуры, пока настольный плеер работает в фоновом режиме.

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="Иллюстрации при запуске и главное меню во время воспроизведения" width="760">
</p>

## 〢 ✨ Возможности

- Шесть режимов плеера, обложка текущего трека и опциональный визуализатор на базе CAVA.
- Синхронизированные или обычные тексты песен, локальный кэш и редактор LRC.
- Палитра команд, локальная статистика прослушивания и опциональная проверка обновлений.

[Главное меню](../../assets/screenshots/current/home.png) ·
[Палитра команд](../../assets/screenshots/current/command-palette.png) ·
[Визуализатор](../../assets/screenshots/current/visualizer.png) ·
[Тексты песен](../../assets/screenshots/current/lyrics.png) ·
[Статистика прослушивания](../../assets/screenshots/current/history.png)

<a name="установка"></a>

## 〢 📦 Установка

### Готовые исполняемые файлы

Скачайте актуальный архив для Linux x86_64, установщик или пакет Arch Linux на странице [релизов GitHub](https://github.com/wintercraxker/SpottyTUI/releases/latest).

| Дистрибутив | Способ установки |
| --- | --- |
| Linux x86_64 | Установщик для текущего пользователя |
| Linux x86_64 | Архив с готовыми исполняемыми файлами |
| Arch Linux | Нативный пакет `.pkg.tar.zst` |
| Linux с Rust | Cargo |

### Установщик для Linux

Скачайте `install.sh` из последнего выпуска, ознакомьтесь с его содержимым и выполните:

```sh
sh install.sh --version v0.14.0
```

Установщик проверяет контрольные суммы SHA-256 перед заменой файлов и сохраняет настройки и историю прослушивания.

### Архив с готовой сборкой

Скачайте архив для Linux и его контрольную сумму в один каталог:

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

Скачайте пакет Arch Linux из файлов выпуска:

```sh
sudo pacman -U ./spotty-tui-0.14.0-1-x86_64.pkg.tar.zst
```

### Установка через Cargo

Установите версию напрямую по тегу выпуска:

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.14.0
```

### Установка из исходного кода

В Linux со стабильной версией Rust и Cargo выполните в корне репозитория:

```sh
cargo install --locked --path .
spotty --version
```

Cargo устанавливает обе команды, `spotty` и `spotty-tui`.

### Настройка оболочки

Если Bash или Zsh не находит `spotty`, добавьте соответствующий каталог bin.

Для установщика из выпуска:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Для Cargo:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Настройку Fish, постоянную настройку оболочки, выбор другого каталога установки Cargo и другие способы установки см. в [руководстве по установке](../../docs/installation.md).

<a name="быстрый-старт"></a>

## 〢 🎧 Быстрый старт

1. Включите трек в Spotify или другом настольном плеере с поддержкой MPRIS.
2. Запустите `spotty` и выберите **Start Player**. Нажмите **Esc**, чтобы пропустить заставку.
3. Используйте **Space** для воспроизведения или паузы, **/** для команд и **F1** для справки.

Откройте плеер напрямую:

```sh
spotty --player
```

Проверьте наличие нового выпуска:

```sh
spotty update --check
```

[Медиаплееры](../../assets/screenshots/current/players.png) ·
[Контекстная справка](../../assets/screenshots/current/context-help.png) ·
[Запуск с PNG](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[Минимальный режим](../../assets/screenshots/current/startup-minimal.png)

<a name="режимы-плеера"></a>

## 〢 🎵 Режимы плеера

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| Обложка и полный набор элементов управления | Занимает меньше места по высоте | Обложка и сведения о треке |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| Минималистичный режим воспроизведения | Реальные полосы звуковых частот от CAVA | Для невысоких или плавающих окон |

## 〢 🎨 Персонализация

Настройте цвета в **Theme Studio**, измените компоновку в **Layout Studio** и делитесь сочетаниями клавиш из **Keybinding Studio**. Раздел Settings объединяет параметры воспроизведения, обложек и интеграций.

[Редактор тем](../../assets/screenshots/current/themes.png) ·
[Редактор компоновки](../../assets/screenshots/current/layout.png) ·
[Редактор сочетаний клавиш](../../assets/screenshots/current/keys.png) ·
[Настройки](../../assets/screenshots/current/settings.png)

## 〢 🔗 Интеграции

- [Last.fm](../../docs/lastfm.md) поддерживает Now Playing, скробблинг и постоянную очередь при её включении.
- [Discord Rich Presence](../../docs/discord.md) передаёт сведения о треке настольному клиенту, используя публичный ID вашего приложения.

## 〢 ⚡ Производительность

За 30 минут воспроизведения в режиме Classic в изолированной сессии MPRIS обе версии использовали в среднем **0.03% одного ядра процессора**. Среднее значение RSS по замерам выросло с **14.09 MiB** в 0.13.0 до **14.36 MiB** в 0.14.0. Во время паузы ни одна версия не отрисовывала кадры.

| Показатель | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| Средняя загрузка CPU | 0.03% | 0.03% |
| Средний RSS | 14.09 MiB | 14.36 MiB |
| Пиковый RSS | 14.12 MiB | 14.39 MiB |
| Прямой запуск Classic | 5.52 ms | 5.38 ms |
| Дополнительные кадры на паузе | 0 | 0 |
| Вспомогательные процессы в Classic | 0 | 0 |

[Полный отчёт и исходные данные](../../benchmarks/README.md)

<a name="документация"></a>

## 〢 📚 Документация

| Руководство | Описание |
| --- | --- |
| [Установка](../../docs/installation.md) | Способы установки и настройка оболочки |
| [Конфигурация](../../docs/configuration.md) | Параметры и настройка приложения |
| [Персонализация](../../docs/customization.md) | Темы, компоновка и внешний вид |
| [Сочетания клавиш](../../docs/keybindings.md) | Навигация и управление воспроизведением |
| [Тексты песен](../../docs/lyrics.md) | Синхронизация текстов и редактирование LRC |
| [Last.fm](../../docs/lastfm.md) | Аутентификация и скробблинг |
| [Discord](../../docs/discord.md) | Настройка Rich Presence |
| [Устранение неполадок](../../docs/troubleshooting.md) | Распространённые проблемы и способы их решения |
| [Производительность](../../docs/performance.md) | Методика замеров |
| [Разработка](../../docs/development.md) | Сборка и разработка Spotty TUI |

Запустите `spotty doctor --sanitized`, чтобы получить отчёт, который можно проверить и приложить к обращению.

## 〢 🤝 Участие в проекте

Мы рады вкладу в проект, сообщениям об ошибках и предложениям новых возможностей.

[Руководство для участников](../../CONTRIBUTING.md) ·
[Кодекс поведения](../../CODE_OF_CONDUCT.md) ·
[Как сообщить о проблеме безопасности](../../SECURITY.md) ·
[Список изменений](../../CHANGELOG.md)

## 〢 📜 Лицензия

Код Spotty распространяется под [лицензией MIT](../../LICENSE). На баннере и иллюстрациях при запуске изображена Агнес Тахион из *Umamusume: Pretty Derby* от Cygames. См. [правила для фанатских работ](https://umamusume.jp/derivativework_guidelines/).

Проект использует Ratatui, Crossterm, MPRIS, LRCLIB и CAVA.

В демонстрации звучит *Night on the Docks - Sax* Кевина Маклауда
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Перед распространением отдельно проверьте наличие разрешений на использование иллюстраций и обложек альбомов.
