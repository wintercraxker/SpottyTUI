<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <a href="README.zh-CN.md">🇨🇳 简体中文</a> |
  <a href="README.zh-TW.md">🇹🇼 繁體中文</a> |
  <a href="README.ja.md">🇯🇵 日本語</a> |
  <a href="README.ko.md">🇰🇷 한국어</a> |
  <strong>🇪🇸 Español</strong> |
  <a href="README.fr.md">🇫🇷 Français</a> |
  <a href="README.de.md">🇩🇪 Deutsch</a> |
  <a href="README.pt-BR.md">🇧🇷 Português (Brasil)</a> |
  <a href="README.ru.md">🇷🇺 Русский</a>
</p>

<p align="center">
  <img src="../../assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>Tu música en tu terminal.</strong><br>
  Un complemento musical para la terminal de Linux, creado con Rust y Ratatui.
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="Última versión">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust estable">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="Licencia MIT">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="Estrellas en GitHub">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">Descargar</a> ·
  <a href="#instalaci%C3%B3n">Instalar</a> ·
  <a href="#inicio-r%C3%A1pido">Inicio rápido</a> ·
  <a href="#vistas-del-reproductor">Vistas del reproductor</a> ·
  <a href="#documentaci%C3%B3n">Documentación</a>
</p>

## 〢 🌿 Descripción general

Spotty TUI lleva Spotify y otros reproductores **MPRIS** a tu terminal de Linux. Consulta qué está sonando, controla la reproducción y cambia de reproductor con el teclado mientras el reproductor de escritorio funciona en segundo plano.

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="Retratos de arranque y lanzador con reproducción real" width="760">
</p>

## 〢 ✨ Funciones

- Seis vistas del reproductor, portada de la pista en reproducción y un visualizador opcional con CAVA.
- Letras sincronizadas o en texto plano, con caché local y editor LRC.
- Paleta de comandos, panel local de escucha y comprobación opcional de actualizaciones.

[Lanzador](../../assets/screenshots/current/home.png) ·
[Paleta de comandos](../../assets/screenshots/current/command-palette.png) ·
[Visualizador](../../assets/screenshots/current/visualizer.png) ·
[Letras](../../assets/screenshots/current/lyrics.png) ·
[Panel de escucha](../../assets/screenshots/current/history.png)

<a name="instalación"></a>

## 〢 📦 Instalación

### Binarios precompilados

Descarga el archivo comprimido de Linux x86_64, el instalador o el paquete de Arch Linux más reciente desde [GitHub Releases](https://github.com/wintercraxker/SpottyTUI/releases/latest).

| Distribución | Método de instalación |
| --- | --- |
| Linux x86_64 | Instalador de usuario |
| Linux x86_64 | Archivo de binarios precompilados |
| Arch Linux | Paquete nativo `.pkg.tar.zst` |
| Linux con Rust | Cargo |

### Instalador para Linux

Descarga y revisa `install.sh` de la última versión y, a continuación, ejecuta:

```sh
sh install.sh --version v0.15.0
```

El instalador verifica las sumas SHA-256 antes de reemplazar archivos y conserva tu configuración y tu historial de escucha.

### Archivo precompilado

Descarga el archivo de Linux y su suma de comprobación en el mismo directorio:

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

Descarga el paquete de Arch Linux entre los archivos adjuntos de la versión:

```sh
sudo pacman -U ./spotty-tui-0.15.0-1-x86_64.pkg.tar.zst
```

### Instalación con Cargo

Instala directamente desde la versión etiquetada:

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.15.0
```

### Instalación desde el código fuente

Desde la raíz del repositorio en Linux, con Rust estable y Cargo:

```sh
cargo install --locked --path .
spotty --version
```

Cargo instala tanto `spotty` como `spotty-tui`.

### Configuración de la shell

Si Bash o Zsh no encuentran `spotty`, añade el directorio bin correspondiente.

Para el instalador de la versión:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Para Cargo:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Para Fish, la configuración permanente de la shell, los directorios raíz personalizados de Cargo u otras opciones de instalación, consulta la [guía de instalación](../../docs/installation.md).

<a name="inicio-rápido"></a>

## 〢 🎧 Inicio rápido

1. Reproduce una pista en Spotify u otro reproductor de escritorio compatible con MPRIS.
2. Ejecuta `spotty` y elige **Start Player**. Pulsa **Esc** para omitir el arranque.
3. Usa **Space** para reproducir o pausar, **/** para los comandos y **F1** para la ayuda.

Abre directamente el reproductor:

```sh
spotty --player
```

Comprueba si hay una versión nueva:

```sh
spotty update --check
```

[Reproductores multimedia](../../assets/screenshots/current/players.png) ·
[Ayuda contextual](../../assets/screenshots/current/context-help.png) ·
[Arranque en PNG](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[Mínimo](../../assets/screenshots/current/startup-minimal.png)

<a name="vistas-del-reproductor"></a>

## 〢 🎵 Vistas del reproductor

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| Portada y controles completos | Ocupa menos espacio vertical | Portada y detalles de la pista |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| Reproducción minimalista | Bandas de audio reales de CAVA | Para ventanas de poca altura o flotantes |

## 〢 🎨 Personalización

Ajusta los colores en **Theme Studio**, reorganiza el reproductor en **Layout Studio** y comparte atajos desde **Keybinding Studio**. Settings agrupa las opciones de reproducción, portadas e integraciones.

[Estudio de temas](../../assets/screenshots/current/themes.png) ·
[Estudio de diseño](../../assets/screenshots/current/layout.png) ·
[Estudio de atajos](../../assets/screenshots/current/keys.png) ·
[Configuración](../../assets/screenshots/current/settings.png)

## 〢 🔗 Integraciones

- [Last.fm](../../docs/lastfm.md) admite Now Playing, scrobbling y una cola persistente al habilitarla.
- [Discord Rich Presence](../../docs/discord.md) comparte los detalles de la pista con el cliente de escritorio mediante el ID público de tu aplicación.

## 〢 ⚡ Rendimiento

En 30 minutos de reproducción en Classic dentro de una sesión MPRIS aislada, ambas versiones promediaron **0.03% de un núcleo de CPU**. La RSS media muestreada subió de **14.09 MiB** en 0.13.0 a **14.36 MiB** en 0.14.0. Ambas versiones dibujaron cero fotogramas durante la pausa.

| Métrica | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| CPU media | 0.03% | 0.03% |
| RSS media | 14.09 MiB | 14.36 MiB |
| RSS máxima | 14.12 MiB | 14.39 MiB |
| Arranque directo de Classic | 5.52 ms | 5.38 ms |
| Fotogramas adicionales en pausa | 0 | 0 |
| Procesos auxiliares en Classic | 0 | 0 |

[Informe completo y datos brutos](../../benchmarks/README.md)

<a name="documentación"></a>

## 〢 📚 Documentación

| Guía | Descripción |
| --- | --- |
| [Instalación](../../docs/installation.md) | Métodos de instalación y configuración de la shell |
| [Configuración](../../docs/configuration.md) | Ajustes y configuración de la aplicación |
| [Personalización](../../docs/customization.md) | Temas, diseños y apariencia |
| [Atajos de teclado](../../docs/keybindings.md) | Navegación y controles de reproducción |
| [Letras](../../docs/lyrics.md) | Letras sincronizadas y edición LRC |
| [Last.fm](../../docs/lastfm.md) | Autenticación y scrobbling |
| [Discord](../../docs/discord.md) | Configuración de Rich Presence |
| [Solución de problemas](../../docs/troubleshooting.md) | Problemas comunes y soluciones |
| [Rendimiento](../../docs/performance.md) | Metodología de las pruebas de rendimiento |
| [Desarrollo](../../docs/development.md) | Compilación y desarrollo de Spotty TUI |

Ejecuta `spotty doctor --sanitized` para generar un informe que puedas revisar y compartir en un issue.

## 〢 🤝 Contribuciones

Las contribuciones, los informes de errores y las sugerencias de funciones son bienvenidos.

[Guía de contribución](../../CONTRIBUTING.md) ·
[Código de conducta](../../CODE_OF_CONDUCT.md) ·
[Informes de seguridad](../../SECURITY.md) ·
[Historial de cambios](../../CHANGELOG.md)

## 〢 📜 Licencia

El código de Spotty se publica bajo la [licencia MIT](../../LICENSE). El banner y las ilustraciones de arranque muestran a Agnes Tachyon, de *Umamusume: Pretty Derby*, de Cygames. Consulta las [directrices para obras de fans](https://umamusume.jp/derivativework_guidelines/).

El proyecto utiliza Ratatui, Crossterm, MPRIS, LRCLIB y CAVA.

En la demostración suena *Night on the Docks - Sax*, de Kevin MacLeod
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Comprueba por separado los permisos de las ilustraciones y las portadas de álbumes antes de redistribuirlas.
