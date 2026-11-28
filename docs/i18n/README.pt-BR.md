<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <a href="README.zh-CN.md">🇨🇳 简体中文</a> |
  <a href="README.zh-TW.md">🇹🇼 繁體中文</a> |
  <a href="README.ja.md">🇯🇵 日本語</a> |
  <a href="README.ko.md">🇰🇷 한국어</a> |
  <a href="README.es.md">🇪🇸 Español</a> |
  <a href="README.fr.md">🇫🇷 Français</a> |
  <a href="README.de.md">🇩🇪 Deutsch</a> |
  <strong>🇧🇷 Português (Brasil)</strong> |
  <a href="README.ru.md">🇷🇺 Русский</a>
</p>

<p align="center">
  <img src="../../assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>Sua música no seu terminal.</strong><br>
  Um companheiro musical para o terminal do Linux, desenvolvido com Rust e Ratatui.
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="Versão mais recente">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust estável">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="Licença MIT">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="Estrelas no GitHub">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">Baixar</a> ·
  <a href="#instala%C3%A7%C3%A3o">Instalar</a> ·
  <a href="#in%C3%ADcio-r%C3%A1pido">Início rápido</a> ·
  <a href="#visualiza%C3%A7%C3%B5es-do-player">Visualizações do player</a> ·
  <a href="#documenta%C3%A7%C3%A3o">Documentação</a>
</p>

## 〢 🌿 Visão geral

Spotty TUI traz o Spotify e outros players **MPRIS** para o terminal do Linux. Veja o que está tocando, controle a reprodução e troque de player pelo teclado enquanto o player de desktop roda em segundo plano.

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="Retratos da inicialização e menu principal com reprodução real" width="760">
</p>

## 〢 ✨ Recursos

- Seis visualizações do player, capa da faixa em reprodução e um visualizador opcional com CAVA.
- Letras sincronizadas ou em texto simples, com cache local e editor LRC.
- Paleta de comandos, painel local de audição e verificação opcional de atualizações.

[Menu principal](../../assets/screenshots/current/home.png) ·
[Paleta de comandos](../../assets/screenshots/current/command-palette.png) ·
[Visualizador](../../assets/screenshots/current/visualizer.png) ·
[Letras](../../assets/screenshots/current/lyrics.png) ·
[Painel de audição](../../assets/screenshots/current/history.png)

<a name="instalação"></a>

## 〢 📦 Instalação

### Binários pré-compilados

Baixe o arquivo Linux x86_64, o instalador ou o pacote Arch Linux mais recente no [GitHub Releases](https://github.com/wintercraxker/SpottyTUI/releases/latest).

| Distribuição | Método de instalação |
| --- | --- |
| Linux x86_64 | Instalador para o usuário |
| Linux x86_64 | Arquivo com binários pré-compilados |
| Arch Linux | Pacote nativo `.pkg.tar.zst` |
| Linux com Rust | Cargo |

### Instalador para Linux

Baixe e inspecione `install.sh` da versão mais recente e, em seguida, execute:

```sh
sh install.sh --version v0.14.0
```

O instalador verifica as somas SHA-256 antes de substituir arquivos e preserva suas configurações e seu histórico de audição.

### Arquivo pré-compilado

Baixe o arquivo Linux e sua soma de verificação para o mesmo diretório:

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

Baixe o pacote Arch Linux nos arquivos da versão:

```sh
sudo pacman -U ./spotty-tui-0.14.0-1-x86_64.pkg.tar.zst
```

### Instalação com Cargo

Instale diretamente da versão marcada com uma tag:

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.14.0
```

### Instalação a partir do código-fonte

Na raiz do repositório, no Linux, com Rust estável e Cargo:

```sh
cargo install --locked --path .
spotty --version
```

O Cargo instala tanto `spotty` quanto `spotty-tui`.

### Configuração do shell

Se o Bash ou o Zsh não encontrar `spotty`, adicione o diretório bin correspondente.

Para o instalador da versão:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Para o Cargo:

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Para o Fish, a configuração permanente do shell, diretórios raiz personalizados do Cargo ou outras opções de instalação, consulte o [guia de instalação](../../docs/installation.md).

<a name="início-rápido"></a>

## 〢 🎧 Início rápido

1. Toque uma faixa no Spotify ou em outro player de desktop compatível com MPRIS.
2. Execute `spotty` e selecione **Start Player**. Pressione **Esc** para pular a inicialização.
3. Use **Space** para tocar ou pausar, **/** para comandos e **F1** para ajuda.

Abra o player diretamente:

```sh
spotty --player
```

Verifique se há uma nova versão:

```sh
spotty update --check
```

[Players de mídia](../../assets/screenshots/current/players.png) ·
[Ajuda contextual](../../assets/screenshots/current/context-help.png) ·
[Inicialização em PNG](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[Mínimo](../../assets/screenshots/current/startup-minimal.png)

<a name="visualizações-do-player"></a>

## 〢 🎵 Visualizações do player

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| Capa e controles completos | Ocupa menos espaço vertical | Capa e detalhes da faixa |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| Reprodução minimalista | Bandas de áudio reais do CAVA | Para janelas baixas ou flutuantes |

## 〢 🎨 Personalização

Ajuste as cores no **Theme Studio**, reorganize o player no **Layout Studio** e compartilhe atalhos no **Keybinding Studio**. Settings reúne as opções de reprodução, capas e integrações.

[Estúdio de temas](../../assets/screenshots/current/themes.png) ·
[Estúdio de layouts](../../assets/screenshots/current/layout.png) ·
[Estúdio de atalhos](../../assets/screenshots/current/keys.png) ·
[Configurações](../../assets/screenshots/current/settings.png)

## 〢 🔗 Integrações

- O [Last.fm](../../docs/lastfm.md) oferece Now Playing, scrobbling e uma fila persistente quando ativada.
- O [Discord Rich Presence](../../docs/discord.md) compartilha detalhes da faixa com o cliente de desktop usando o ID público do seu aplicativo.

## 〢 ⚡ Desempenho

Durante 30 minutos de reprodução na visualização Classic em uma sessão MPRIS isolada, as duas versões usaram em média **0.03% de um núcleo da CPU**. A RSS média amostrada subiu de **14.09 MiB** na 0.13.0 para **14.36 MiB** na 0.14.0. Nenhuma das duas renderizou quadros durante a pausa.

| Métrica | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| CPU média | 0.03% | 0.03% |
| RSS média | 14.09 MiB | 14.36 MiB |
| Pico de RSS | 14.12 MiB | 14.39 MiB |
| Inicialização direta do Classic | 5.52 ms | 5.38 ms |
| Quadros adicionais durante a pausa | 0 | 0 |
| Processos auxiliares no Classic | 0 | 0 |

[Relatório completo e dados brutos](../../benchmarks/README.md)

<a name="documentação"></a>

## 〢 📚 Documentação

| Guia | Descrição |
| --- | --- |
| [Instalação](../../docs/installation.md) | Métodos de instalação e configuração do shell |
| [Configuração](../../docs/configuration.md) | Preferências e configuração do aplicativo |
| [Personalização](../../docs/customization.md) | Temas, layouts e aparência |
| [Atalhos de teclado](../../docs/keybindings.md) | Navegação e controles de reprodução |
| [Letras](../../docs/lyrics.md) | Letras sincronizadas e edição LRC |
| [Last.fm](../../docs/lastfm.md) | Autenticação e scrobbling |
| [Discord](../../docs/discord.md) | Configuração do Rich Presence |
| [Solução de problemas](../../docs/troubleshooting.md) | Problemas comuns e soluções |
| [Desempenho](../../docs/performance.md) | Metodologia dos testes de desempenho |
| [Desenvolvimento](../../docs/development.md) | Compilação e desenvolvimento do Spotty TUI |

Execute `spotty doctor --sanitized` para gerar um relatório que você pode revisar e compartilhar em uma issue.

## 〢 🤝 Contribuições

Contribuições, relatos de bugs e sugestões de recursos são bem-vindos.

[Guia de contribuição](../../CONTRIBUTING.md) ·
[Código de conduta](../../CODE_OF_CONDUCT.md) ·
[Relato de problemas de segurança](../../SECURITY.md) ·
[Histórico de alterações](../../CHANGELOG.md)

## 〢 📜 Licença

O código do Spotty é disponibilizado sob a [licença MIT](../../LICENSE). O banner e as ilustrações da inicialização retratam Agnes Tachyon, de *Umamusume: Pretty Derby*, da Cygames. Consulte as [diretrizes para obras de fãs](https://umamusume.jp/derivativework_guidelines/).

O projeto usa Ratatui, Crossterm, MPRIS, LRCLIB e CAVA.

A demonstração toca *Night on the Docks - Sax*, de Kevin MacLeod
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

Verifique separadamente as permissões das ilustrações e das capas de álbuns antes de redistribuí-las.
