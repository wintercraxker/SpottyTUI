<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <a href="README.zh-CN.md">🇨🇳 简体中文</a> |
  <a href="README.zh-TW.md">🇹🇼 繁體中文</a> |
  <a href="README.ja.md">🇯🇵 日本語</a> |
  <a href="README.ko.md">🇰🇷 한국어</a> |
  <a href="README.es.md">🇪🇸 Español</a> |
  <a href="README.fr.md">🇫🇷 Français</a> |
  <strong>🇩🇪 Deutsch</strong> |
  <a href="README.pt-BR.md">🇧🇷 Português (Brasil)</a> |
  <a href="README.ru.md">🇷🇺 Русский</a>
</p>

<p align="center">
  <img src="../../assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>Deine Musik in deinem Terminal.</strong><br>
  Ein Musikbegleiter für das Linux-Terminal, entwickelt mit Rust und Ratatui.
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="Neueste Version">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Stabiles Rust">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="MIT-Lizenz">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="GitHub-Sterne">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">Herunterladen</a> ·
  <a href="#installation">Installieren</a> ·
  <a href="#schnellstart">Schnellstart</a> ·
  <a href="#player-ansichten">Player-Ansichten</a> ·
  <a href="#dokumentation">Dokumentation</a>
</p>

## 〢 🌿 Überblick

Spotty TUI bringt Spotify und andere **MPRIS**-fähige Player in dein Linux-Terminal. Sieh, welcher Titel gerade läuft, steuere die Wiedergabe und wechsle per Tastatur zwischen Playern, während dein Desktop-Player im Hintergrund läuft.

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="Startporträts und Hauptmenü bei laufender Musikwiedergabe" width="760">
</p>

## 〢 ✨ Funktionen

- Sechs Player-Ansichten, das Cover des laufenden Titels und ein optionaler Visualizer mit CAVA.
- Synchronisierte Liedtexte oder Klartext mit lokalem Cache und LRC-Editor.
- Befehlspalette, lokale Hörstatistik und optionale Suche nach Updates.

[Hauptmenü](../../assets/screenshots/current/home.png) ·
[Befehlspalette](../../assets/screenshots/current/command-palette.png) ·
[Visualizer](../../assets/screenshots/current/visualizer.png) ·
[Liedtexte](../../assets/screenshots/current/lyrics.png) ·
[Hörstatistik](../../assets/screenshots/current/history.png)

<a name="installation"></a>

## 〢 📦 Installation

### Vorkompilierte Programme

Lade das aktuelle Linux-x86_64-Archiv, das Installationsskript oder das Arch-Linux-Paket von [GitHub Releases](https://github.com/wintercraxker/SpottyTUI/releases/latest) herunter.

| Distribution | Installationsmethode |
| --- | --- |
| Linux x86_64 | Installation für das eigene Benutzerkonto |
| Linux x86_64 | Archiv mit vorkompilierten Programmen |
| Arch Linux | Natives `.pkg.tar.zst`-Paket |
| Linux mit Rust | Cargo |

### Installationsskript für Linux

Lade `install.sh` aus der neuesten Version herunter, prüfe das Skript und führe es anschließend aus:

```sh
sh install.sh --version v0.15.0
```

Das Skript prüft die SHA-256-Prüfsummen vor dem Ersetzen von Dateien und behält deine Einstellungen und deinen Hörverlauf bei.

### Vorkompiliertes Archiv

Lade das Linux-Archiv und seine Prüfsumme in dasselbe Verzeichnis herunter:

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

Lade das Arch-Linux-Paket aus den Dateien der Veröffentlichung herunter:

```sh
sudo pacman -U ./spotty-tui-0.15.0-1-x86_64.pkg.tar.zst
```

### Mit Cargo installieren

Installiere die veröffentlichte Version direkt über ihren Tag:

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.15.0
```

### Aus dem Quellcode installieren

Führe im Stammverzeichnis des Repositorys unter Linux mit stabilem Rust und Cargo Folgendes aus:

```sh
cargo install --locked --path .
spotty --version
```

Cargo installiert sowohl `spotty` als auch `spotty-tui`.

### Shell einrichten

Wenn Bash oder Zsh `spotty` nicht findet, füge das passende bin-Verzeichnis hinzu.

Für das Installationsskript der Version:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Für Cargo:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Hinweise zu Fish, dauerhaften Shell-Einstellungen, eigenen Cargo-Installationsverzeichnissen und weiteren Optionen stehen in der [Installationsanleitung](../../docs/installation.md).

<a name="schnellstart"></a>

## 〢 🎧 Schnellstart

1. Spiele einen Titel in Spotify oder einem anderen MPRIS-fähigen Desktop-Player ab.
2. Starte `spotty` und wähle **Start Player**. Mit **Esc** überspringst du den Startbildschirm.
3. Mit **Space** steuerst du Wiedergabe und Pause, mit **/** öffnest du die Befehle und mit **F1** die Hilfe.

Öffne den Player direkt:

```sh
spotty --player
```

Suche nach einer neuen Version:

```sh
spotty update --check
```

[Mediaplayer](../../assets/screenshots/current/players.png) ·
[Kontexthilfe](../../assets/screenshots/current/context-help.png) ·
[Start mit PNG](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[Minimal](../../assets/screenshots/current/startup-minimal.png)

<a name="player-ansichten"></a>

## 〢 🎵 Player-Ansichten

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| Cover und alle Bedienelemente | Geringerer Platzbedarf in der Höhe | Cover und Titeldetails |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| Minimalistische Wiedergabe | Echte Audiofrequenzbänder von CAVA | Für niedrige oder schwebende Fenster |

## 〢 🎨 Anpassung

Passe die Farben in **Theme Studio** an, ordne den Player in **Layout Studio** neu an und teile Tastenkürzel über **Keybinding Studio**. Settings bündelt die Optionen für Wiedergabe, Cover und Integrationen.

[Theme-Editor](../../assets/screenshots/current/themes.png) ·
[Layout-Editor](../../assets/screenshots/current/layout.png) ·
[Tastenkürzel-Editor](../../assets/screenshots/current/keys.png) ·
[Einstellungen](../../assets/screenshots/current/settings.png)

## 〢 🔗 Integrationen

- [Last.fm](../../docs/lastfm.md) unterstützt Now Playing, Scrobbling und eine dauerhafte Warteschlange, wenn diese aktiviert ist.
- [Discord Rich Presence](../../docs/discord.md) teilt Titeldetails über deine öffentliche Anwendungs-ID mit dem Desktop-Client.

## 〢 ⚡ Leistung

Bei 30 Minuten Wiedergabe in der Classic-Ansicht innerhalb einer isolierten MPRIS-Sitzung nutzten beide Versionen im Mittel **0.03% eines CPU-Kerns**. Der gemessene RSS-Mittelwert stieg von **14.09 MiB** in 0.13.0 auf **14.36 MiB** in 0.14.0. Während der Pause zeichneten beide Versionen keine Frames.

| Messwert | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| Durchschnittliche CPU-Auslastung | 0.03% | 0.03% |
| Durchschnittlicher RSS | 14.09 MiB | 14.36 MiB |
| Spitzenwert des RSS | 14.12 MiB | 14.39 MiB |
| Direktstart von Classic | 5.52 ms | 5.38 ms |
| Zusätzliche Frames während der Pause | 0 | 0 |
| Hilfsprozesse in Classic | 0 | 0 |

[Vollständiger Bericht und Rohdaten](../../benchmarks/README.md)

<a name="dokumentation"></a>

## 〢 📚 Dokumentation

| Anleitung | Beschreibung |
| --- | --- |
| [Installation](../../docs/installation.md) | Installationsmethoden und Shell-Einrichtung |
| [Konfiguration](../../docs/configuration.md) | Anwendungseinstellungen und Konfiguration |
| [Anpassung](../../docs/customization.md) | Themes, Layouts und Darstellung |
| [Tastenkürzel](../../docs/keybindings.md) | Navigation und Wiedergabesteuerung |
| [Liedtexte](../../docs/lyrics.md) | Synchronisierte Liedtexte und LRC-Bearbeitung |
| [Last.fm](../../docs/lastfm.md) | Authentifizierung und Scrobbling |
| [Discord](../../docs/discord.md) | Konfiguration von Rich Presence |
| [Fehlerbehebung](../../docs/troubleshooting.md) | Häufige Probleme und Lösungen |
| [Leistung](../../docs/performance.md) | Benchmark-Methodik |
| [Entwicklung](../../docs/development.md) | Spotty TUI kompilieren und weiterentwickeln |

Führe `spotty doctor --sanitized` aus, um einen Bericht zu erstellen, den du prüfen und in einem Issue teilen kannst.

## 〢 🤝 Mitwirken

Beiträge, Fehlermeldungen und Funktionsvorschläge sind willkommen.

[Leitfaden zum Mitwirken](../../CONTRIBUTING.md) ·
[Verhaltenskodex](../../CODE_OF_CONDUCT.md) ·
[Sicherheitsprobleme melden](../../SECURITY.md) ·
[Änderungsprotokoll](../../CHANGELOG.md)

## 〢 📜 Lizenz

Der Code von Spotty steht unter der [MIT-Lizenz](../../LICENSE). Das Banner und die Startillustrationen zeigen Agnes Tachyon aus *Umamusume: Pretty Derby* von Cygames. Beachte die [Richtlinien für Fanwerke](https://umamusume.jp/derivativework_guidelines/).

Das Projekt verwendet Ratatui, Crossterm, MPRIS, LRCLIB und CAVA.

In der Demo läuft *Night on the Docks - Sax* von Kevin MacLeod
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Prüfe vor der Weitergabe die Rechte an den Illustrationen und Albumcovern separat.
