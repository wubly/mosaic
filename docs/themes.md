# Themes

The default theme, **Material 3**, takes its colours from the artwork of what's playing. A theme can change the
colours, fonts, shapes and layout.

**Settings → Appearance → New theme** writes a file with the colours you see now, selects it and
leaves it for you to edit; **Open themes folder** shows where it is (`themes/` in Mosaic's data
folder, e.g. `~/.local/share/mosaic/themes/` on Linux). Saving a file applies it immediately.
A mistake is shown under the theme list, and the last working version stays on screen.

Each `.toml` file in the folder is one theme. Every key is optional:

| Key | Default | Meaning |
|---|---|---|
| `name` | file name | Shown in Settings |
| `mode` | `"dark"` | `"dark"` or `"light"`: the scheme generated for colours you don't list |
| `seed` | from artwork | Generate the colours from this one instead |
| `backdrop` | dark: `true`, light: `false` | The blurred artwork behind the window |
| `panel_opacity` | `0.58` | The main panel over the backdrop, `0` to `1` |
| `[colors]` | generated | Individual colours, `#rgb`, `#rrggbb` or `#rrggbbaa` |

| Colour | Used for |
|---|---|
| `primary` / `on_primary` | main buttons, sliders, highlights / what's drawn on them |
| `primary_container` / `on_primary_container` | selected chips and toggles / their text |
| `surface` | window background and the tint of the main panel |
| `on_surface` / `on_surface_variant` | text / secondary text and idle icons |
| `surface_container`, `_high`, `_highest` | cards, menus, raised items |
| `outline` / `outline_variant` | strong borders / dividers, slider tracks |
| `error`, `error_container`, `on_error_container` | error messages |

Some colours stay fixed: service brand dots, and the dark labels and icons drawn over artwork.

## Fonts: `[font]`

| Key | Meaning |
|---|---|
| `family` | The whole interface: any installed font, by family name. Default `"Roboto Flex"` |
| `headings` | Page titles |
| `lyrics` | Lyric lines |
| `files` | Font files to load, relative to the themes folder, e.g. `["MyFont.ttf"]` |

To use a font file, list it in `files` and name its family in `family`.

## Shapes: `[style]`

`radius` multiplies every corner: `0` is square, `1` the default, up to `4`.
`hover` multiplies how strongly things light up under the pointer (`0` to `3`).

`[style.panel]`, `[style.card]`, `[style.popup]`, `[style.button]` and `[style.chip]` each take:

| Key | Meaning |
|---|---|
| `radius` | Corner radius in pixels (ignores the multiplier) |
| `outline` | Outline width in pixels; `0` removes it |
| `outline_color` | `#rrggbb` or `#rrggbbaa` |
| `shadow` | Drop shadow blur in pixels; `0` removes it |

Panels are the main page and the lyrics column, and their settings also style the player bar.
Cards are the grouped rows in Settings and similar pages; popups are menus, tooltips and floating panels.

## Layout: `[layout]`

| Key | Default | Values |
|---|---|---|
| `rail` | `"left"` | `"left"`, `"right"`, `"top"`, `"bottom"` |
| `rail_labels` | `true` | `false` shows icons only |
| `rail_style` | `"stacked"` | `"list"` makes an upright rail a sidebar of rows, icon beside label |
| `player` | `"bottom"` | `"bottom"`, `"top"` |
| `lyrics` | `"right"` | `"right"`, `"left"` |
| `gap` | `16` | Space between panels, `0` to `48` |
| `margin` | `16` | Space around the window's edge, `0` to `64` |
| `scale` | `1.0` | Zoom for the whole interface, `0.6` to `2` |
| `titlebar` | `40` | Height of the title bar, `28` to `64` |

The player bar's height and the lyrics width are still set by dragging their edges.

## Sizes: `[sizes]`

| Key | Default | Meaning |
|---|---|---|
| `text` | `1.0` | Scales all text, `0.8` to `1.3` (`layout.scale` zooms everything instead) |
| `weight` | `"normal"` | `"light"`, `"normal"`, `"medium"`, `"bold"` |
| `heading` / `heading_weight` | `28` / `"normal"` | Page titles |
| `row` | `1.0` | Height of track rows, `0.9` to `1.8` |
| `tile` | `1.0` | Size of artwork tiles, `0.7` to `1.6` |

## Controls: `[controls.*]`

| Table | Keys |
|---|---|
| `[controls.slider]` | `thickness`, `wave` (`0` is straight), `wavelength`, `thumb` (`"pill"`, `"round"`, `"none"`), `thumb_size`, `color`, `track_color` |
| `[controls.switch]` | `scale`, `radius`, `on`, `off`, `knob_on`, `knob_off` |
| `[controls.input]` | `radius`, `outline`, `outline_color`, `background` |
| `[controls.scrollbar]` | `width`, `radius`, `color` |

## What the rail and player bar show: `[items]`

Each list is what appears, in order; leave an item out to hide it.

- `rail`: `home`, `library`, `queue`, `soundcloud`, `spotify`, `youtube`, `monochrome`, `device`,
  `settings`, plus `divider` (a short line) and `spacer` (pushes the rest to the far end).
  Write `"#title"` for a section heading (upright rails only).
  Settings is added back if you leave it out. Hidden pages are still reachable from Ctrl+K.
- `player_left`, `player_center`, `player_right`: `cover`, `title`, `like`, `shuffle`,
  `previous`, `play`, `next`, `repeat`, `seek`, `video`, `tune`, `mini`, `lyrics`, `devices`,
  `volume`. Any item can go in any zone, once. An empty zone gives its room to the others.

```toml
[items]
rail = ["home", "library", "queue", "spacer", "settings"]
player_left = ["previous", "play", "next"]
player_center = ["seek"]
player_right = ["title", "cover", "volume"]
```

Now Playing, the mini player and onboarding keep their own arrangement.

## Examples

Ready-made themes are in [`docs/themes/`](themes/); copy one into your themes folder.

Square and monospaced, navigation on top:

```toml
name = "Terminal"
seed = "#33ff66"
backdrop = false

[font]
family = "Liberation Mono"

[style]
radius = 0

[style.panel]
outline = 2
outline_color = "#33ff66"

[layout]
rail = "top"
gap = 8
margin = 8
```

Recolour from one colour:

```toml
name = "Forest"
seed = "#2e7d32"
```

Black, with the accent still following the artwork:

```toml
name = "Black"
backdrop = false
panel_opacity = 1.0

[colors]
surface = "#000000"
surface_container = "#0c0c0c"
surface_container_high = "#141414"
surface_container_highest = "#1e1e1e"
```

Light:

```toml
name = "Paper"
mode = "light"
seed = "#8d6e63"
```
