# Velqor

A desktop music player for Linux, written in Rust with `eframe`/`egui`. It brings your **local library** and **YouTube Music** together in one interface, with an equalizer, spectrum visualizer, lyrics, playlists, listening statistics, and desktop integration (MPRIS and Discord).

> Velqor is an independent project, not affiliated with YouTube or Google. The integration uses unofficial APIs, which may change and stop working without notice.

## Screenshots

### Home screen

![Home screen](assets/screenshots/inicio.png)

The app's home page: greeting, quick shortcuts (search, library, liked songs, playlists), recently played tracks, and the playback bar fixed at the bottom with a spectrum visualizer and controls.

### Library

![Library](assets/screenshots/biblioteca.png)

Your entire local library unified with YouTube Music: featured track artwork (now playing), metadata (format, sample rate, source), and a track table with title, artist, album, and duration.

### Liked songs

![Liked songs](assets/screenshots/curtidas.png)

Liked tracks (local and YouTube Music) with artwork, title, artist, album, and duration; the mosaic playlist cover and the current track highlighted in the bottom bar.

### Appearance (settings)

![Appearance](assets/screenshots/aparencia.png)

Appearance tab: accent and background colors with pickers and presets, glass mode with opacity, cover-based colors, live preview, and wallpaper (PNG, JPG, WebP, or GIF, including animated ones).

### Library folders (settings)

![Library folders](assets/screenshots/biblioteca-pastas.png)

Library tab: watched folders, track count, adding folders by drag and drop or by pasting a path, and supported formats.

### Equalizer (settings)

![Equalizer](assets/screenshots/equalizador.webp)

10-band equalizer (31 Hz to 16 kHz) with presets (Flat, Bass, Rock, Pop, Voice, Electronic), volume normalization, and audio effects.

### Audio (settings)

![Audio](assets/screenshots/audio.webp)

Audio output, player volume, playback speed (0.5x to 2x), and sleep timer (15/30/45/60 min).

### Offline cache (settings)

![Offline cache](assets/screenshots/cache.webp)

Optional cache (off by default): current usage, configurable limit (512 MB to 20 GB or custom), and removal of the least-played tracks when it fills up.

### Shortcuts (settings)

![Shortcuts](assets/screenshots/atalhos.webp)

Keyboard shortcuts: play/pause, previous/next track, search, and open/close settings.

## Table of contents

- [Features](#features)
- [Installation](#installation)
- [Building from source](#building-from-source)
- [Usage](#usage)
- [Where data is stored](#where-data-is-stored)
- [Architecture and modules](#architecture-and-modules)
- [Development](#development)
- [License](#license)

## Features

### Local library

- Formats: MP3, FLAC, WAV, OGG, M4A, AAC, and Opus.
- Reads tags and embedded artwork; when there are no tags, uses the file name.
- SQLite index: only new or modified files have their tags read again.
- Folders are watched, and the list updates when files appear, disappear, or change.
- Folders can be added by dragging them onto the window.

### YouTube Music

- Search with suggestions, separated into songs, artists, albums, and playlists. Results from your library appear alongside them.
- Artist pages (popular tracks, albums, singles, playlists, and related artists), album pages, and playlist pages.
- Artist radio.
- With an account connected: likes, history, liking tracks, saving albums and playlists, and following artists.
- Comments for the current track.
- Playback starts while the download is still in progress.
- **Download track** saves the audio to a `Velqor` folder inside your music folder.
- Audio quality for YouTube Music: low, medium, or high.

### Offline cache

- Optional and **off by default**.
- Configurable limit: from 512 MB to 20 GB, or a custom value (minimum 64 MB).
- When full, it can remove the tracks least recently used or stop storing new ones.
- Cached tracks appear on the **Offline** page.

### Playback and audio

- Queue with reordering and track removal.
- Shuffle and repeat modes (off, queue, or track).
- Speed from 0.5x to 2x.
- 10-band equalizer (31 Hz to 16 kHz), with Flat, Bass, Rock, Pop, Voice, and Electronic presets.
- Volume normalization.
- Sleep timer for 15, 30, 45, or 60 minutes.
- Real-time spectrum visualizer (bars) or waveform, reflecting the audio after equalization, with configurable style and frame rate (30/60/120 FPS or automatic), in its own settings tab.
- Effects: bass boost, slowed, reverb, slowed + reverb, and nightcore.
- The app reopens on the last played track.
- A fullscreen lyrics view with a large vinyl-style cover and two styles: **Lyrics** (current line highlighted) and **Karaoke** (current line fills in as it is sung).

### Lyrics

- YouTube tracks: searches for the track's lyrics.
- Local files: reads an `.lrc` or `.txt` file with the same name in the same folder.
- Time-stamped lyrics (LRC) highlight the current line and power karaoke mode.

### Organization and statistics

- Your own playlists, no account needed, with mosaic covers.
- Likes and history.
- Right-click menu: play next, add to queue or a playlist, go to artist or album, copy link or path, and download.
- Statistics page with a pie chart by artist, track, or album, for the last 7 days, 30 days, or all time. A play counts after 30 seconds (or half the track, for short tracks).

### Appearance

- Accent and background colors, with presets and color pickers.
- Glass mode with adjustable opacity and optional custom glass color.
- Wallpaper in PNG, JPG, WebP, or GIF (including animated ones), also by drag and drop, with adjustable dimming.
- UI colors that follow the current track's cover art.
- Opening animation (short, full, or off).
- Panel styles: gradient, glass, solid, outline, and AMOLED.
- System font, text color, corner rounding, and interface scale.

### Languages

- Interface in Portuguese, English, and Spanish.
- Switch in **Settings › Language**, applied immediately; on first launch the app follows the system language.
- Text coming from YouTube Music changes language after restarting Velqor.

### System integration

- **MPRIS:** control via media keys, `playerctl`, Waybar, and other widgets.
- **Discord Rich Presence:** track, cover, and time, when the Discord desktop app is running; configurable in the Discord settings tab.
- On close: go to the tray (StatusNotifierItem), minimize, or quit. In the tray there is no window, only the player. Opening Velqor again brings back the same instance.
- In GNOME, the tray icon needs the AppIndicator extension; in Waybar, it needs the `tray` module.
- Works while the window is hidden or on another workspace (for example, on Hyprland/Wayland): playback, track changes, and MPRIS controls continue.

## Installation

On the [releases page](https://github.com/wyvern9565656/velqor/releases/latest) there are two binaries for Linux x86_64:

- `velqor-linux-x86_64` — the player.
- `velqor-login-linux-x86_64` — the Google login window.

Download both and keep them in the same folder if you want to use Google login; the player looks for `velqor-login` next to itself. If you only want to listen to music or import browser cookies, only `velqor` is needed.

```sh
chmod +x velqor-linux-x86_64 velqor-login-linux-x86_64
./velqor-linux-x86_64
```

> **Google login:** `velqor-login` is a separate binary on purpose: it uses a WebView (webkit2gtk) to open the Google page and capture the session cookies, a heavy dependency that is only needed for this step. Keeping login out of the player keeps `velqor` smaller and avoids requiring webkit2gtk for users who only listen to music or import browser cookies. Without it, you can still import your browser session or paste cookies.

`ffmpeg` is used as a fallback when YouTube does not offer direct audio, so having it installed is recommended.

## Building from source

Velqor is pure Rust and builds on any Linux distribution with a recent Rust toolchain and the native audio, window, and WebView libraries. Package names vary between distributions; below are the most common recipes (and any derivatives of them, such as Manjaro, Garuda, Linux Mint, Pop!_OS, etc.).

**Arch and derivatives (EndeavourOS, Manjaro, Garuda…)**

```sh
sudo pacman -S --needed base-devel alsa-lib libx11 wayland libxkbcommon gtk3 webkit2gtk-4.1 dbus openssl ffmpeg
```

**Fedora**

```sh
sudo dnf install gcc gcc-c++ make pkgconf-pkg-config alsa-lib-devel libX11-devel wayland-devel \
  libxkbcommon-devel gtk3-devel webkit2gtk4.1-devel dbus-devel openssl-devel fontconfig-devel ffmpeg-free
```

`ffmpeg-free` is already available in Fedora's repositories; if you want the full package, install `ffmpeg` from RPM Fusion.

**Debian / Ubuntu**

```sh
sudo apt install build-essential pkg-config libasound2-dev libx11-dev libwayland-dev \
  libxkbcommon-dev libgtk-3-dev libwebkit2gtk-4.1-dev libdbus-1-dev libssl-dev ffmpeg
```

> On other distributions, look for the equivalent development packages (`alsa-lib`, `libX11`, `wayland`, `libxkbcommon`, `gtk3`, `webkit2gtk-4.1`, `dbus`, `openssl`, `fontconfig`) and `pkg-config`. `wry`/`tao` are compiled even when building only `velqor`, so `gtk3` and `webkit2gtk-4.1` are needed at build time; the prebuilt `velqor` binary, however, does not require webkit2gtk at runtime.

Then:

```sh
git clone https://github.com/wyvern9565656/velqor.git
cd velqor
cargo build --release
./target/release/velqor
```

The build produces `velqor` and `velqor-login` in `target/release/`.

## Usage

1. Open **Settings** (`F3`) and add your music folders under **Library**, or drag a folder onto the window.
2. To use your account, choose **Connect YouTube Music**. There are three ways:
   - **Connect with Google**, in its own window;
   - **Import from browser** (Brave, Chrome, Chromium, or Firefox);
   - paste cookies or a `cookies.txt` file.
3. Type in the search bar and press `Enter` to search YouTube Music.

> Cookies grant access to your account. Never share them or include them in a bug report.

### Shortcuts

| Action | Key |
|---|---|
| Play / pause | `Space` |
| Previous track | `←` |
| Next track | `→` |
| Search | `Ctrl` + `F` |
| Open settings | `F3` |
| Close settings | `Esc` |

## Where data is stored

Default paths on Linux:

| Location | Contents |
|---|---|
| `~/.config/velqor/` | Settings, playlists, history, likes, statistics, library index (`library.db`), cache index, and the log (`velqor.log`) |
| `~/.local/share/velqor/` | Cached audio, cover art, and YouTube session data |

JSON files are written atomically and keep up to three backups (`.bak1` to `.bak3`). If one is corrupted, the app keeps a `.corrupt` copy and tries to recover from a backup.

### Logs and troubleshooting

The log is written to `~/.config/velqor/velqor.log` (rotated to `velqor.log.1` when it reaches 2 MB) and records startup timings, playback and streaming events, errors, panics with a backtrace, and UI stalls: if the interface thread stops responding for more than 1 s, the watchdog writes a warning with how long it was stuck and another line when it recovers. Slow blocks (storage writes, track list drawing, statistics aggregation, etc.) also log their duration.

The default level is `info`. Set `VELQOR_LOG=debug` for more detail (cover retries, event batches) or `VELQOR_LOG=warn` / `VELQOR_LOG=error` to reduce noise.

## Architecture and modules

The interface (`app`) holds the general state and talks to separate services: audio, YouTube Music (asynchronous commands and events), Discord (its own thread), the tray, and MPRIS.

```
file or stream → decoder → equalizer (dsp) → spectrum analyzer → output
```

### Entry point and interface

| Module | Responsibility |
|---|---|
| `main.rs` | Entry point, window, and command-line options |
| `app.rs` | Central state (`VelqorApp`), `new`, theme, and the `eframe` loop (`logic`/`ui`) |
| `app/player.rs` | Play/pause, next/previous, seek, volume, and audio loading |
| `app/library_ctl.rs` | Local library, history, likes, and open/close settings |
| `app/yt_events.rs` | YouTube Music events and Google login |
| `app/navigation.rs` | Page switching and opening artists, albums, and playlists |
| `app/covers.rs` | Artwork and images (requests, decoding, textures) |
| `app/integrations.rs` | MPRIS and Discord Rich Presence |
| `app/lifecycle.rs` | Window lifecycle, tray, and background loading |
| `app/tick.rs` | Per-frame loop and hidden-window loop |
| `app/visuals.rs` | Splash, panel colors, and wallpaper |
| `app/viz.rs` | Audio visualizer and the Visualizer/Discord settings tabs |
| `app/immersive.rs` | Fullscreen lyrics and karaoke view |
| `app/header.rs` | Header, search bar, and suggestions |
| `app/panels.rs` | Sidebar, page introduction, "now playing", and footer |
| `app/home.rs` · `search_page.rs` · `browse.rs` · `table.rs` | Pages: home, search, artist/album/playlist, and track table |
| `app/dock.rs` · `transport.rs` | Queue/lyrics/comments and playback bar |
| `app/connect.rs` | YouTube Music connection screen |
| `app/settings_window.rs` · `appearance.rs` · `personalize.rs` · `language_tab.rs` | Settings window and the Appearance, Personalize, and Language tabs |
| `app/types.rs` | Pages, tabs, and interface types |
| `app/widgets.rs` | Track list and time/number formatting |
| `app/helpers.rs` | Greeting, recent tracks, and local lyrics |
| `app/settings.rs` | Shortcuts tab |
| `app/wallpaper.rs` | Wallpaper loading and animation |
| `app/mpris_impl.rs` | Connects MPRIS commands to player actions |
| `ui.rs` | Theme, colors, fonts, and drawing components |
| `paint.rs` | Artwork, cards, section titles, and search loading skeleton |
| `context.rs` | Right-click menu and track download |
| `splash.rs` | Opening animation |
| `i18n.rs` | Interface translations (pt/en/es) and system language detection |
| `i18n_table.rs` | Translation table used by `tr()` |

### Playback and audio

| Module | Responsibility |
|---|---|
| `playback.rs` | Current track, play/pause, and position, separated from the interface |
| `audio.rs` | Player (`rodio`), reading a file during download, and FFT |
| `dsp.rs` | Equalizer filters and normalization |
| `eq.rs` | Equalizer screen and audio effects |

### Library and data

| Module | Responsibility |
|---|---|
| `model.rs` | Main structures: track, settings, album, artist, playlist |
| `library.rs` | Folder scanning, tags, and artwork |
| `index.rs` | Incremental SQLite index |
| `watch.rs` | Folder watching |
| `storage.rs` | Reading and writing JSON, with backups |
| `playlists.rs` | User playlists and queue editing |
| `stats.rs` | Listening history and statistics page |
| `cache.rs` | Offline audio cache and its settings screen |
| `cover.rs` | Artwork processing and dominant color |
| `lyrics.rs` | Plain and LRC lyrics parsing |

### Integrations

| Module | Responsibility |
|---|---|
| `ytmusic.rs` | Search (parallel queries and fast suggestions), navigation, account, and streaming (via `rustypipe`) |
| `ytwrite.rs` | Like, save, and follow on the account |
| `tray.rs` | Tray icon (StatusNotifierItem) and single-instance handling |
| `bin/velqor-login.rs` | Login window (WebView) that captures the session |
| `discord.rs` | Rich Presence via local IPC |
| `mpris.rs` | MPRIS interface |

### Diagnostics

| Module | Responsibility |
|---|---|
| `logger.rs` | File logging with rotation, panic hook, and UI watchdog |
| `bench.rs` | Startup, memory, and visualizer measurements |

## Development

```sh
cargo test                                   # tests
./target/release/velqor --bench              # startup and memory timings, without opening the window
./target/release/velqor --bench-spectrum     # per-frame cost of the visualizer
```

## License

GPL-3.0 — see [LICENSE](LICENSE). The Outfit font, included in `assets/fonts/`, is under the [OFL](assets/fonts/OFL.txt) license.
