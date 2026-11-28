<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <a href="README.zh-CN.md">🇨🇳 简体中文</a> |
  <a href="README.zh-TW.md">🇹🇼 繁體中文</a> |
  <a href="README.ja.md">🇯🇵 日本語</a> |
  <a href="README.ko.md">🇰🇷 한국어</a> |
  <a href="README.es.md">🇪🇸 Español</a> |
  <strong>🇫🇷 Français</strong> |
  <a href="README.de.md">🇩🇪 Deutsch</a> |
  <a href="README.pt-BR.md">🇧🇷 Português (Brasil)</a> |
  <a href="README.ru.md">🇷🇺 Русский</a>
</p>

<p align="center">
  <img src="../../assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>Votre musique dans votre terminal.</strong><br>
  Un compagnon musical pour le terminal Linux, développé avec Rust et Ratatui.
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="Dernière version">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust stable">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="Licence MIT">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="Étoiles sur GitHub">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">Télécharger</a> ·
  <a href="#installation">Installer</a> ·
  <a href="#d%C3%A9marrage-rapide">Démarrage rapide</a> ·
  <a href="#vues-du-lecteur">Vues du lecteur</a> ·
  <a href="#documentation">Documentation</a>
</p>

## 〢 🌿 Présentation

Spotty TUI donne accès à Spotify et aux autres lecteurs **MPRIS** depuis votre terminal Linux. Consultez le titre en cours, contrôlez la lecture et changez de lecteur au clavier pendant que votre lecteur de bureau tourne en arrière-plan.

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="Portraits de démarrage et lanceur en cours de lecture réelle" width="760">
</p>

## 〢 ✨ Fonctionnalités

- Six vues du lecteur, pochette du titre en cours et visualiseur CAVA facultatif.
- Paroles synchronisées ou en texte simple, avec cache local et éditeur LRC.
- Palette de commandes, tableau de bord d’écoute local et vérification facultative des mises à jour.

[Lanceur](../../assets/screenshots/current/home.png) ·
[Palette de commandes](../../assets/screenshots/current/command-palette.png) ·
[Visualiseur](../../assets/screenshots/current/visualizer.png) ·
[Paroles](../../assets/screenshots/current/lyrics.png) ·
[Tableau de bord d’écoute](../../assets/screenshots/current/history.png)

<a name="installation"></a>

## 〢 📦 Installation

### Binaires précompilés

Téléchargez la dernière archive Linux x86_64, le programme d’installation ou le paquet Arch Linux depuis les [versions GitHub](https://github.com/wintercraxker/SpottyTUI/releases/latest).

| Distribution | Méthode d’installation |
| --- | --- |
| Linux x86_64 | Installation pour l’utilisateur |
| Linux x86_64 | Archive de binaires précompilés |
| Arch Linux | Paquet natif `.pkg.tar.zst` |
| Linux avec Rust | Cargo |

### Programme d’installation pour Linux

Téléchargez et examinez le fichier `install.sh` de la dernière version, puis exécutez :

```sh
sh install.sh --version v0.14.0
```

Le programme d’installation vérifie les sommes SHA-256 avant de remplacer les fichiers. Il conserve vos réglages et votre historique d’écoute.

### Archive précompilée

Téléchargez l’archive Linux et sa somme de contrôle dans le même répertoire :

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

Téléchargez le paquet Arch Linux dans les fichiers de la version :

```sh
sudo pacman -U ./spotty-tui-0.14.0-1-x86_64.pkg.tar.zst
```

### Installer avec Cargo

Installez directement la version associée au tag :

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.14.0
```

### Installer depuis les sources

Sous Linux, à la racine du dépôt, avec Rust stable et Cargo :

```sh
cargo install --locked --path .
spotty --version
```

Cargo installe `spotty` et `spotty-tui`.

### Configuration du shell

Si Bash ou Zsh ne trouve pas `spotty`, ajoutez le répertoire bin correspondant.

Pour le programme d’installation de la version :

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Pour Cargo :

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Pour Fish, la configuration permanente du shell, un répertoire d’installation Cargo personnalisé ou d’autres options, consultez le [guide d’installation](../../docs/installation.md).

<a name="démarrage-rapide"></a>

## 〢 🎧 Démarrage rapide

1. Lancez un titre dans Spotify ou dans un autre lecteur de bureau compatible MPRIS.
2. Exécutez `spotty` et sélectionnez **Start Player**. Appuyez sur **Esc** pour passer l’écran de démarrage.
3. Utilisez **Space** pour lire ou mettre en pause, **/** pour les commandes et **F1** pour l’aide.

Ouvrez directement le lecteur :

```sh
spotty --player
```

Vérifiez si une nouvelle version est disponible :

```sh
spotty update --check
```

[Lecteurs multimédias](../../assets/screenshots/current/players.png) ·
[Aide contextuelle](../../assets/screenshots/current/context-help.png) ·
[Démarrage en PNG](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[Mode minimal](../../assets/screenshots/current/startup-minimal.png)

<a name="vues-du-lecteur"></a>

## 〢 🎵 Vues du lecteur

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| Pochette et commandes complètes | Occupe moins de place en hauteur | Pochette et détails du titre |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| Lecture minimaliste | Bandes de fréquences audio réelles de CAVA | Pour les fenêtres peu hautes ou flottantes |

## 〢 🎨 Personnalisation

Ajustez les couleurs dans **Theme Studio**, réorganisez le lecteur dans **Layout Studio** et partagez les raccourcis depuis **Keybinding Studio**. Settings regroupe les réglages de lecture, des pochettes et des intégrations.

[Atelier des thèmes](../../assets/screenshots/current/themes.png) ·
[Atelier de mise en page](../../assets/screenshots/current/layout.png) ·
[Atelier des raccourcis](../../assets/screenshots/current/keys.png) ·
[Réglages](../../assets/screenshots/current/settings.png)

## 〢 🔗 Intégrations

- [Last.fm](../../docs/lastfm.md) prend en charge Now Playing, le scrobbling et une file d’attente persistante lorsqu’elle est activée.
- [Discord Rich Presence](../../docs/discord.md) partage les détails du titre avec le client de bureau à l’aide de l’identifiant public de votre application.

## 〢 ⚡ Performances

Sur 30 minutes de lecture en vue Classic dans une session MPRIS isolée, les deux versions ont utilisé en moyenne **0.03% d’un cœur de processeur**. La RSS moyenne échantillonnée est passée de **14.09 MiB** en 0.13.0 à **14.36 MiB** en 0.14.0. Les deux versions ont affiché zéro image pendant la pause.

| Mesure | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| CPU moyen | 0.03% | 0.03% |
| RSS moyenne | 14.09 MiB | 14.36 MiB |
| Pic de RSS | 14.12 MiB | 14.39 MiB |
| Démarrage direct de Classic | 5.52 ms | 5.38 ms |
| Images supplémentaires en pause | 0 | 0 |
| Processus auxiliaires en vue Classic | 0 | 0 |

[Rapport complet et données brutes](../../benchmarks/README.md)

<a name="documentation"></a>

## 〢 📚 Documentation

| Guide | Description |
| --- | --- |
| [Installation](../../docs/installation.md) | Méthodes d’installation et configuration du shell |
| [Configuration](../../docs/configuration.md) | Réglages et configuration de l’application |
| [Personnalisation](../../docs/customization.md) | Thèmes, mises en page et apparence |
| [Raccourcis clavier](../../docs/keybindings.md) | Navigation et commandes de lecture |
| [Paroles](../../docs/lyrics.md) | Paroles synchronisées et édition LRC |
| [Last.fm](../../docs/lastfm.md) | Authentification et scrobbling |
| [Discord](../../docs/discord.md) | Configuration de Rich Presence |
| [Dépannage](../../docs/troubleshooting.md) | Problèmes courants et solutions |
| [Performances](../../docs/performance.md) | Méthodologie des mesures |
| [Développement](../../docs/development.md) | Compilation et développement de Spotty TUI |

Exécutez `spotty doctor --sanitized` pour obtenir un rapport que vous pouvez relire et joindre à un ticket.

## 〢 🤝 Contributions

Les contributions, les signalements de bugs et les suggestions de fonctionnalités sont les bienvenus.

[Guide de contribution](../../CONTRIBUTING.md) ·
[Code de conduite](../../CODE_OF_CONDUCT.md) ·
[Signalement de problèmes de sécurité](../../SECURITY.md) ·
[Journal des modifications](../../CHANGELOG.md)

## 〢 📜 Licence

Le code de Spotty est publié sous [licence MIT](../../LICENSE). La bannière et les illustrations de démarrage représentent Agnes Tachyon, de *Umamusume: Pretty Derby* par Cygames. Consultez les [directives relatives aux créations de fans](https://umamusume.jp/derivativework_guidelines/).

Le projet utilise Ratatui, Crossterm, MPRIS, LRCLIB et CAVA.

La démonstration utilise *Night on the Docks - Sax*, de Kevin MacLeod
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Vérifiez séparément les droits sur les illustrations et les pochettes d’album avant de les redistribuer.
