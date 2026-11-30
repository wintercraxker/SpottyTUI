<p align="center">
  <a href="../../README.md">🇺🇸 English</a> |
  <a href="README.zh-CN.md">🇨🇳 简体中文</a> |
  <a href="README.zh-TW.md">🇹🇼 繁體中文</a> |
  <a href="README.ja.md">🇯🇵 日本語</a> |
  <strong>🇰🇷 한국어</strong> |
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
  <strong>내 음악을 내 터미널에서.</strong><br>
  Rust와 Ratatui로 만든 Linux 터미널용 음악 도구입니다.
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">
    <img src="https://img.shields.io/github/v/release/wintercraxker/SpottyTUI?style=for-the-badge&amp;label=Release&amp;color=16A34A" alt="최신 릴리스">
  </a>
  <img src="https://img.shields.io/badge/Rust-stable-15803D?style=for-the-badge&amp;logo=rust&amp;logoColor=white" alt="Rust 안정 버전">
  <img src="https://img.shields.io/badge/Platform-Linux-166534?style=for-the-badge&amp;logo=linux&amp;logoColor=white" alt="Linux">
  <a href="../../LICENSE">
    <img src="https://img.shields.io/badge/License-MIT-16A34A?style=for-the-badge" alt="MIT 라이선스">
  </a>
  <a href="https://github.com/wintercraxker/SpottyTUI">
    <img src="https://img.shields.io/github/stars/wintercraxker/SpottyTUI?style=for-the-badge&amp;color=15803D" alt="GitHub 스타">
  </a>
</p>

<p align="center">
  <a href="https://github.com/wintercraxker/SpottyTUI/releases/latest">다운로드</a> ·
  <a href="#%EC%84%A4%EC%B9%98">설치</a> ·
  <a href="#%EB%B9%A0%EB%A5%B8-%EC%8B%9C%EC%9E%91">빠른 시작</a> ·
  <a href="#%ED%94%8C%EB%A0%88%EC%9D%B4%EC%96%B4-%EB%B3%B4%EA%B8%B0">플레이어 보기</a> ·
  <a href="#%EB%AC%B8%EC%84%9C">문서</a>
</p>

## 〢 🌿 개요

Spotty TUI를 사용하면 Linux 터미널에서 Spotify와 다른 **MPRIS** 호환 플레이어를 이용할 수 있습니다. 데스크톱 플레이어가 백그라운드에서 실행되는 동안 키보드로 재생 중인 곡을 확인하고 재생을 제어하거나 플레이어를 전환할 수 있습니다.

<p align="center">
  <img src="../../assets/screenshots/current/demo.gif" alt="시작 화면의 캐릭터 일러스트와 실제 재생 상태가 표시된 런처" width="760">
</p>

## 〢 ✨ 기능

- 여섯 가지 플레이어 보기, 재생 중인 곡의 커버, 선택 사항인 CAVA 시각화 도구.
- 동기화 가사와 일반 텍스트 가사, 로컬 캐시와 LRC 편집기.
- 명령 팔레트, 로컬 청취 대시보드, 선택 사항인 업데이트 확인 기능.

[런처](../../assets/screenshots/current/home.png) ·
[명령 팔레트](../../assets/screenshots/current/command-palette.png) ·
[시각화 도구](../../assets/screenshots/current/visualizer.png) ·
[가사](../../assets/screenshots/current/lyrics.png) ·
[청취 대시보드](../../assets/screenshots/current/history.png)

<a name="설치"></a>

## 〢 📦 설치

### 사전 빌드 바이너리

[GitHub Releases](https://github.com/wintercraxker/SpottyTUI/releases/latest)에서 최신 Linux x86_64 압축 파일, 설치 프로그램 또는 Arch Linux 패키지를 다운로드하세요.

| 배포판 | 설치 방법 |
| --- | --- |
| Linux x86_64 | 사용자 영역 설치 프로그램 |
| Linux x86_64 | 사전 빌드 바이너리 압축 파일 |
| Arch Linux | 네이티브 `.pkg.tar.zst` 패키지 |
| Rust가 설치된 Linux | Cargo |

### Linux 설치 프로그램

최신 릴리스에서 `install.sh`를 내려받아 내용을 확인한 뒤 다음 명령을 실행하세요.

```sh
sh install.sh --version v0.15.0
```

설치 프로그램은 파일을 교체하기 전에 SHA-256 체크섬을 검증하며 기존 설정과 청취 기록을 유지합니다.

### 사전 빌드 압축 파일

Linux용 압축 파일과 체크섬 파일을 같은 디렉터리에 다운로드하세요.

```sh
sha256sum -c spotty-tui-linux-x86_64.tar.gz.sha256
tar -xzf spotty-tui-linux-x86_64.tar.gz
./spotty-tui-linux-x86_64/spotty --version
```

### Arch Linux

릴리스 첨부 파일에서 Arch Linux 패키지를 다운로드하세요.

```sh
sudo pacman -U ./spotty-tui-0.15.0-1-x86_64.pkg.tar.zst
```

### Cargo로 설치

태그가 지정된 릴리스에서 바로 설치하세요.

```sh
cargo install --locked --git https://github.com/wintercraxker/SpottyTUI --tag v0.15.0
```

### 소스에서 설치

Linux에서 안정 버전의 Rust와 Cargo를 준비하고 저장소 루트에서 실행하세요.

```sh
cargo install --locked --path .
spotty --version
```

Cargo는 `spotty`와 `spotty-tui`를 모두 설치합니다.

### 셸 설정

Bash나 Zsh에서 `spotty`를 찾지 못하면 해당 bin 디렉터리를 PATH에 추가하세요.

릴리스 설치 프로그램을 사용한 경우

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Cargo를 사용한 경우

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

Fish, 영구적인 셸 설정, 사용자 지정 Cargo 설치 루트 또는 다른 설치 옵션은 [설치 가이드](../../docs/installation.md)를 참고하세요.

<a name="빠른-시작"></a>

## 〢 🎧 빠른 시작

1. Spotify 또는 MPRIS를 지원하는 다른 데스크톱 플레이어에서 곡을 재생하세요.
2. `spotty`를 실행하고 **Start Player**를 선택하세요. **Esc**를 누르면 시작 화면을 건너뜁니다.
3. **Space**로 재생하거나 일시정지하고, **/**로 명령을, **F1**로 도움말을 엽니다.

플레이어를 바로 열려면 다음 명령을 실행하세요.

```sh
spotty --player
```

새 릴리스가 있는지 확인하려면 다음 명령을 실행하세요.

```sh
spotty update --check
```

[미디어 플레이어](../../assets/screenshots/current/players.png) ·
[상황별 도움말](../../assets/screenshots/current/context-help.png) ·
[PNG 시작 화면](../../assets/screenshots/current/startup.png) ·
[Braille](../../assets/screenshots/current/startup-braille.png) ·
[ASCII](../../assets/screenshots/current/startup-ascii.png) ·
[최소 모드](../../assets/screenshots/current/startup-minimal.png)

<a name="플레이어-보기"></a>

## 〢 🎵 플레이어 보기

| Classic | Mini | Focus |
| --- | --- | --- |
| [![Classic](../../assets/screenshots/current/view-1.png)](../../assets/screenshots/current/view-1.png) | [![Mini](../../assets/screenshots/current/view-2.png)](../../assets/screenshots/current/view-2.png) | [![Focus](../../assets/screenshots/current/view-3.png)](../../assets/screenshots/current/view-3.png) |
| 커버와 전체 재생 제어 기능 | 세로 공간 절약 | 커버와 곡 정보 |

| Zen | Spectrum | Compact Bar |
| --- | --- | --- |
| [![Zen](../../assets/screenshots/current/view-4.png)](../../assets/screenshots/current/view-4.png) | [![Spectrum](../../assets/screenshots/current/view-5.png)](../../assets/screenshots/current/view-5.png) | [![Compact Bar](../../assets/screenshots/current/view-6.png)](../../assets/screenshots/current/view-6.png) |
| 간결한 재생 화면 | CAVA의 실제 오디오 주파수 대역 | 높이가 낮거나 떠 있는 창에 적합 |

## 〢 🎨 사용자 지정

**Theme Studio**에서 색상을 조정하고, **Layout Studio**에서 플레이어 배치를 바꾸고, **Keybinding Studio**에서 단축키를 공유할 수 있습니다. Settings에는 재생, 커버 이미지, 연동 옵션이 모여 있습니다.

[테마 스튜디오](../../assets/screenshots/current/themes.png) ·
[레이아웃 스튜디오](../../assets/screenshots/current/layout.png) ·
[단축키 스튜디오](../../assets/screenshots/current/keys.png) ·
[설정](../../assets/screenshots/current/settings.png)

## 〢 🔗 연동

- [Last.fm](../../docs/lastfm.md)은 Now Playing, 재생 기록 전송(scrobbling), 활성화 시 유지되는 영구 대기열을 지원합니다.
- [Discord Rich Presence](../../docs/discord.md)는 공개 애플리케이션 ID를 사용해 곡 정보를 Discord 데스크톱 클라이언트에 공유합니다.

## 〢 ⚡ 성능

격리된 MPRIS 세션에서 Classic 보기로 30분 동안 재생했을 때 두 버전 모두 평균 **CPU 코어 하나의 0.03%**를 사용했습니다. 샘플링한 평균 RSS는 0.13.0의 **14.09 MiB**에서 0.14.0의 **14.36 MiB**로 증가했습니다. 일시정지 중 두 버전 모두 프레임을 그리지 않았습니다.

| 지표 | v0.13.0 | v0.14.0 |
| --- | ---: | ---: |
| 평균 CPU 사용률 | 0.03% | 0.03% |
| 평균 RSS | 14.09 MiB | 14.36 MiB |
| 최대 RSS | 14.12 MiB | 14.39 MiB |
| Classic 바로 실행 | 5.52 ms | 5.38 ms |
| 일시정지 중 추가 프레임 | 0 | 0 |
| Classic의 보조 프로세스 | 0 | 0 |

[전체 보고서 및 원시 데이터](../../benchmarks/README.md)

<a name="문서"></a>

## 〢 📚 문서

| 가이드 | 설명 |
| --- | --- |
| [설치](../../docs/installation.md) | 설치 방법과 셸 설정 |
| [구성](../../docs/configuration.md) | 애플리케이션 설정과 구성 |
| [사용자 지정](../../docs/customization.md) | 테마, 레이아웃 및 모양 |
| [키보드 단축키](../../docs/keybindings.md) | 탐색 및 재생 제어 |
| [가사](../../docs/lyrics.md) | 동기화 가사와 LRC 편집 |
| [Last.fm](../../docs/lastfm.md) | 인증 및 재생 기록 전송 |
| [Discord](../../docs/discord.md) | Rich Presence 설정 |
| [문제 해결](../../docs/troubleshooting.md) | 자주 발생하는 문제와 해결 방법 |
| [성능](../../docs/performance.md) | 벤치마크 측정 방법 |
| [개발](../../docs/development.md) | Spotty TUI 빌드 및 개발 |

`spotty doctor --sanitized`를 실행하면 내용을 검토한 뒤 이슈에 공유할 수 있는 보고서가 생성됩니다.

## 〢 🤝 기여

기여, 버그 제보, 기능 제안을 환영합니다.

[기여 가이드](../../CONTRIBUTING.md) ·
[행동 강령](../../CODE_OF_CONDUCT.md) ·
[보안 문제 신고](../../SECURITY.md) ·
[변경 내역](../../CHANGELOG.md)

## 〢 📜 라이선스

Spotty 코드는 [MIT 라이선스](../../LICENSE)로 공개됩니다. 배너와 시작 일러스트에는 Cygames의 *Umamusume: Pretty Derby*에 등장하는 아그네스 타키온이 그려져 있습니다. [2차 창작 가이드라인](https://umamusume.jp/derivativework_guidelines/)을 참고하세요.

프로젝트는 Ratatui, Crossterm, MPRIS, LRCLIB, CAVA를 사용합니다.

데모에서는 Kevin MacLeod의 *Night on the Docks - Sax*를 재생합니다.
([Incompetech](https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100137),
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).

재배포하기 전에 일러스트와 앨범 커버의 사용 권한을 각각 확인하세요.
