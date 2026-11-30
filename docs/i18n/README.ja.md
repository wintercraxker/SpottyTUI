<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <a href="README.zh-CN.md">🇨🇳 简体中文</a> |
  <a href="README.zh-TW.md">🇹🇼 繁體中文</a> |
  <strong>🇯🇵 日本語</strong> |
  <a href="README.ko.md">🇰🇷 한국어</a> |
  <a href="README.es.md">🇪🇸 Español</a> |
  <a href="README.fr.md">🇫🇷 Français</a> |
  <a href="README.de.md">🇩🇪 Deutsch</a> |
  <a href="README.pt-BR.md">🇧🇷 Português (Brasil)</a> |
  <a href="README.ru.md">🇷🇺 Русский</a>
</p>

<p align="center">
  <img src="../../assets/img/spotty_tui.png" alt="Spotty TUI" width="760">
</p>

<p align="center">
  <strong>音楽を、いつものターミナルで。</strong><br>
  Rust と Ratatui で作られた、Linux ターミナル向けの音楽コンパニオン。
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="最新リリース">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust 安定版">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="MIT ライセンス">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="GitHub のスター数">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">ダウンロード</a> ·
  <a href="#%E3%82%A4%E3%83%B3%E3%82%B9%E3%83%88%E3%83%BC%E3%83%AB">インストール</a> ·
  <a href="#%E3%82%AF%E3%82%A4%E3%83%83%E3%82%AF%E3%82%B9%E3%82%BF%E3%83%BC%E3%83%88">クイックスタート</a> ·
  <a href="#%E3%83%97%E3%83%AC%E3%82%A4%E3%83%A4%E3%83%BC%E8%A1%A8%E7%A4%BA">プレイヤー表示</a> ·
  <a href="#%E3%83%89%E3%82%AD%E3%83%A5%E3%83%A1%E3%83%B3%E3%83%88">ドキュメント</a>
</p>

## 〢 🌿 概要

Spotty TUI を使うと、Spotify やその他の **MPRIS** 対応プレイヤーを Linux ターミナルから操作できます。デスクトップのプレイヤーをバックグラウンドで動かしたまま、再生中の曲の確認、再生操作、プレイヤーの切り替えをキーボードで行えます。

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="起動時のキャラクターイラストと実際の再生内容を表示するランチャー" width="760">
</p>

## 〢 ✨ 機能

- 6 種類のプレイヤー表示、再生中の曲のジャケット表示、オプションの CAVA ビジュアライザー。
- 同期歌詞とプレーンテキストの歌詞に対応し、ローカルキャッシュと LRC エディターを搭載。
- コマンドパレット、ローカルの試聴統計ダッシュボード、オプションの更新確認。

[ランチャー](../../assets/screenshots/current/home.png) ·
[コマンドパレット](../../assets/screenshots/current/command-palette.png) ·
[ビジュアライザー](../../assets/screenshots/current/visualizer.png) ·
[歌詞](../../assets/screenshots/current/lyrics.png) ·
[試聴統計ダッシュボード](../../assets/screenshots/current/history.png)

<a name="インストール"></a>

## 〢 📦 インストール

### ビルド済みバイナリ

[GitHub Releases](https://github.com/wintercraxker/SpottyTUI/releases/latest) から最新の Linux x86_64 用アーカイブ、インストーラー、または Arch Linux パッケージをダウンロードしてください。

| ディストリビューション | インストール方法 |
| --- | --- |
| Linux x86_64 | ユーザー領域にインストール |
| Linux x86_64 | ビルド済みバイナリのアーカイブ |
| Arch Linux | ネイティブの `.pkg.tar.zst` パッケージ |
| Rust が入った Linux | Cargo |

### Linux 用インストーラー

最新リリースの `install.sh` をダウンロードして内容を確認し、次を実行します。

```sh
sh install.sh --version v0.15.0
```

インストーラーはファイルを置き換える前に SHA-256 チェックサムを検証し、既存の設定と試聴履歴を保持します。

### ビルド済みアーカイブ

Linux 用アーカイブとチェックサムファイルを同じディレクトリにダウンロードします。

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

リリースの添付ファイルから Arch Linux パッケージをダウンロードします。

```sh
sudo pacman -U ./spotty-tui-0.15.0-1-x86_64.pkg.tar.zst
```

### Cargo でインストール

タグ付きリリースから直接インストールします。

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.15.0
```

### ソースからインストール

Linux 上で安定版の Rust と Cargo を用意し、リポジトリのルートで次を実行します。

```sh
cargo install --locked --path .
spotty --version
```

Cargo は `spotty` と `spotty-tui` の両方をインストールします。

### シェルの設定

Bash や Zsh で `spotty` が見つからない場合は、対応する bin ディレクトリを PATH に追加してください。

リリースのインストーラーを使った場合

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Cargo を使った場合

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Fish、永続的なシェル設定、Cargo のカスタムインストール先、その他のインストール方法については、[インストールガイド](../../docs/installation.md)を参照してください。

<a name="クイックスタート"></a>

## 〢 🎧 クイックスタート

1. Spotify やその他の MPRIS 対応デスクトッププレイヤーで曲を再生します。
2. `spotty` を実行し、**Start Player** を選択します。**Esc** で起動画面をスキップできます。
3. **Space** で再生・一時停止、**/** でコマンド、**F1** でヘルプを開きます。

プレイヤーを直接開くには、次を実行します。

```sh
spotty --player
```

新しいリリースを確認するには、次を実行します。

```sh
spotty update --check
```

[メディアプレイヤー](../../assets/screenshots/current/players.png) ·
[コンテキストヘルプ](../../assets/screenshots/current/context-help.png) ·
[PNG の起動画面](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[ミニマル](../../assets/screenshots/current/startup-minimal.png)

<a name="プレイヤー表示"></a>

## 〢 🎵 プレイヤー表示

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| ジャケットとすべての再生操作 | 縦方向の占有スペースを削減 | ジャケットと曲の詳細 |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| 最小限の再生表示 | CAVA による実際の音声の周波数帯表示 | 高さの低いウィンドウやフローティングウィンドウ向け |

## 〢 🎨 カスタマイズ

**Theme Studio** で配色を調整し、**Layout Studio** でプレイヤーの配置を変更し、**Keybinding Studio** でショートカットを共有できます。Settings には再生、ジャケット画像、外部連携のオプションがまとまっています。

[テーマスタジオ](../../assets/screenshots/current/themes.png) ·
[レイアウトスタジオ](../../assets/screenshots/current/layout.png) ·
[キーバインドスタジオ](../../assets/screenshots/current/keys.png) ·
[設定](../../assets/screenshots/current/settings.png)

## 〢 🔗 外部連携

- [Last.fm](../../docs/lastfm.md) は Now Playing、再生履歴の送信（scrobbling）、有効にすると利用できる永続キューに対応しています。
- [Discord Rich Presence](../../docs/discord.md) は公開アプリケーション ID を使い、曲の詳細を Discord のデスクトップクライアントに共有します。

## 〢 ⚡ パフォーマンス

隔離された MPRIS セッションで Classic 表示のまま 30 分間再生したところ、両バージョンの CPU 使用率は平均で **1 コアの 0.03%** でした。サンプリングした RSS の平均値は 0.13.0 の **14.09 MiB** から 0.14.0 の **14.36 MiB** に増えました。一時停止中は、どちらのバージョンもフレームを描画しませんでした。

| 指標 | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| 平均 CPU 使用率 | 0.03% | 0.03% |
| 平均 RSS | 14.09 MiB | 14.36 MiB |
| ピーク RSS | 14.12 MiB | 14.39 MiB |
| Classic の直接起動 | 5.52 ms | 5.38 ms |
| 一時停止中の追加フレーム数 | 0 | 0 |
| Classic の補助プロセス数 | 0 | 0 |

[レポート全文と生データ](../../benchmarks/README.md)

<a name="ドキュメント"></a>

## 〢 📚 ドキュメント

| ガイド | 説明 |
| --- | --- |
| [インストール](../../docs/installation.md) | インストール方法とシェルの設定 |
| [設定](../../docs/configuration.md) | アプリケーションの設定と構成 |
| [カスタマイズ](../../docs/customization.md) | テーマ、レイアウト、外観 |
| [キーボードショートカット](../../docs/keybindings.md) | ナビゲーションと再生操作 |
| [歌詞](../../docs/lyrics.md) | 同期歌詞と LRC の編集 |
| [Last.fm](../../docs/lastfm.md) | 認証と再生履歴の送信 |
| [Discord](../../docs/discord.md) | Rich Presence の設定 |
| [トラブルシューティング](../../docs/troubleshooting.md) | よくある問題と解決方法 |
| [パフォーマンス](../../docs/performance.md) | ベンチマークの測定方法 |
| [開発](../../docs/development.md) | Spotty TUI のビルドと開発 |

`spotty doctor --sanitized` を実行すると、内容を確認して issue で共有できるレポートを生成できます。

## 〢 🤝 コントリビュート

コードやドキュメントへの貢献、バグ報告、機能の提案を歓迎します。

[コントリビューションガイド](../../CONTRIBUTING.md) ·
[行動規範](../../CODE_OF_CONDUCT.md) ·
[セキュリティ問題の報告](../../SECURITY.md) ·
[変更履歴](../../CHANGELOG.md)

## 〢 📜 ライセンス

Spotty のコードは [MIT ライセンス](../../LICENSE)で公開されています。バナーや起動時のイラストには、Cygames の作品『*Umamusume: Pretty Derby*』のアグネスタキオンが描かれています。[二次創作ガイドライン](https://umamusume.jp/derivativework_guidelines/)を参照してください。

このプロジェクトは Ratatui、Crossterm、MPRIS、LRCLIB、CAVA を使用しています。

デモでは Kevin MacLeod の *Night on the Docks - Sax* を再生しています。
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

再配布する前に、イラストとアルバムジャケットの使用許諾をそれぞれ確認してください。
