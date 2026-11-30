# AGENTS.md

Guidance for coding agents working in this repository.

## What this is

Mosaic is a desktop music player (SoundCloud, YouTube Music, Spotify, Monochrome and local files in one queue),
written in Rust with [iced](https://iced.rs). All code lives in `native/`, a Cargo workspace. Linux is first-class;
Windows and macOS are supported and built in CI.

- `docs/native-rewrite.md` is the original build spec (milestones M0–M13).
- `native/DECISIONS.md` records every deliberate deviation from that spec and from the old Electron app.
- `docs/spotify-cef-backend.md` covers the Spotify web-view backend.

## Layout (`native/`)

| Path | What it is |
|---|---|
| `crates/core` | model, storage, queue, relevance, stats, lyric timing. No I/O except storage. |
| `crates/audio` | playback engine: decode (symphonia), resample (rubato), output (cpal), DSP (EQ, compressor, loudness), network/push sources. No tokio. |
| `crates/services` | SoundCloud, YouTube, Monochrome, Spotify, lyrics (lrclib), local scanner, images, Discord, catalog search, autoplay, updater |
| `crates/platform` | MPRIS / SMTC / Now Playing, tray, single instance, opening links, dirs |
| `app` | the `mosaic` binary: `player/` (controller), `theme/`, `widgets/`, `views/`, `app.rs` (top-level state and update) |
| `installer` | `mosaic-setup`, the small iced Windows installer, plus `mosaic-pack` |
| `packaging/` | Windows build script, Linux (flatpak, gentoo, metainfo) packaging |
| `spikes/` | throwaway experiments (CEF / WebView2 Spotify). Not workspace members; don't touch unless asked. |

## Build, run, check

Run all cargo commands from `native/`.

```sh
cargo run -p mosaic                 # debug (UI is slow; judge performance on --release)
cargo run --release -p mosaic
cargo build --no-default-features   # without the Spotify player (librespot / web view)
```

Before considering work done, run what CI runs (`.github/workflows/native.yml`, on Linux, Windows and macOS):

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Network tests are ignored by default: `cargo test -- --ignored net_`.

Cargo features on `mosaic`: `debug-cli` and `spotify` (both default). Code behind `cfg(windows)`, `cfg(target_os =
"macos")` or `cfg(target_os = "linux")` must still compile and pass clippy on the other platforms; CI checks all three.

## Seeing changes in the real app

The `debug-cli` feature adds helpers that avoid manual clicking:

- `--debug-view <view>` opens on a given view; `--debug-theme <image>` themes from an image
- `--debug-screenshot <png>` saves only the Mosaic window after a delay and exits (`MOSAIC_SHOT_AFTER_MS` sets the delay)
- `--debug-cmd sc-search|mono-search|sc-stream|lyrics|scan|play|sc-play|queue-play …` exercises services headlessly (players start at volume 0; `MOSAIC_DEBUG_VOLUME` overrides)
- `--data-dir <path>` uses a separate profile and single-instance lock, so a test run doesn't hand off to the user's running Mosaic

Useful env vars: `MOSAIC_LOG=debug`, `MOSAIC_REDUCED_MOTION=1`, `MOSAIC_SLOW_MOTION=<n>`, `MOSAIC_DECORATIONS=0|1`.
Windows release builds use the GUI subsystem, so CLI output only shows in debug builds there.

## Conventions

- Keep idle CPU near zero: subscriptions and animation frames run only while something moves or plays
  (see `PlayerController::wants_tick`, `widgets::appear`). Don't add always-on ticks.
- Widget styles take a `Palette` by value; colours come from the dynamic Material You palette in `theme/`, not hard-coded values.
- When you deliberately deviate from the spec or from established behaviour, add a one-line `Mn:` / version-prefixed
  entry to `native/DECISIONS.md`.
- Commit subjects are short and prefixed by area, e.g. `native: …`, `ui: …`.

## Changelog and releases

- `native/CHANGELOG.md` is the user's voice and doubles as the release notes. Don't write or rewrite it unless asked.
  When asked to add entries, match the existing style (lowercase, casual, one short `- ` line per user-visible change)
  and only append; never reword or reorder existing lines.
- Don't choose a minor/major version bump yourself; the maintainer decides. A bump must update together:
  `[workspace.package] version` in `native/Cargo.toml`, the path-dependency versions in `app/Cargo.toml` and
  `crates/services/Cargo.toml`, `Cargo.lock` (`cargo update -w`), the tag example in `native/README.md`, the
  `<release>` entry in `packaging/linux/app.mosaic.player.metainfo.xml`, and the `## <version>` heading in the changelog.
- Releases are cut by pushing a `v<version>` tag matching the workspace version; `.github/workflows/release.yml`
  builds and publishes everything. Don't push tags or commit unless asked.
