//! User themes: TOML files in the themes folder, applied over the artwork palette.
//! The format is documented in `docs/themes.md`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use iced::Color;
use material_colors::color::Rgb;
use serde::Deserialize;

use super::controls::Controls;
use super::dynamic::{light_palette_from_seed, palette_from_seed, DEFAULT_SEED};
use super::fonts;
use super::items::Items;
use super::look::{Layout, Look, Surface};
use super::palette::Palette;
use super::sizes::{self, Sizes};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

/// Every key is optional: what a theme leaves out keeps following the artwork.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomTheme {
    name: Option<String>,
    #[serde(default)]
    mode: Mode,
    /// Generate the colours from this one instead of from the artwork.
    #[serde(default, deserialize_with = "opt_colour")]
    seed: Option<Color>,
    backdrop: Option<bool>,
    panel_opacity: Option<f32>,
    #[serde(default)]
    colors: Overrides,
    #[serde(default)]
    font: fonts::Choice,
    #[serde(default)]
    style: Style,
    #[serde(default)]
    layout: Layout,
    #[serde(default)]
    controls: Controls,
    #[serde(default)]
    sizes: Sizes,
    #[serde(default)]
    items: Items,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Style {
    radius: Option<f32>,
    hover: Option<f32>,
    panel: Surface,
    card: Surface,
    popup: Surface,
    button: Surface,
    chip: Surface,
}

impl Style {
    fn look(&self) -> Look {
        Look {
            radius: self.radius.map_or(1.0, |r| r.clamp(0.0, 4.0)),
            panel: self.panel,
            card: self.card,
            popup: self.popup,
            button: self.button,
            chip: self.chip,
            hover: self.hover.map_or(1.0, |h| h.clamp(0.0, 3.0)),
            controls: Controls::default(),
        }
    }
}

macro_rules! overrides {
    ($($field:ident),* $(,)?) => {
        #[derive(Clone, Debug, Default, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Overrides {
            $(#[serde(default, deserialize_with = "opt_colour")] $field: Option<Color>,)*
        }

        impl Overrides {
            fn apply(&self, p: &mut Palette) {
                $(if let Some(c) = self.$field { p.$field = c; })*
            }
        }

        /// The `[colors]` keys and what `p` has for each, in file order.
        fn entries(p: &Palette) -> Vec<(&'static str, Color)> {
            vec![$((stringify!($field), p.$field)),*]
        }
    };
}

overrides!(
    primary,
    on_primary,
    primary_container,
    on_primary_container,
    surface,
    on_surface,
    on_surface_variant,
    surface_container,
    surface_container_high,
    surface_container_highest,
    outline,
    outline_variant,
    error,
    error_container,
    on_error_container,
);

/// `#rgb`, `#rrggbb` or `#rrggbbaa`.
fn parse_colour(s: &str) -> Option<Color> {
    let hex = s.strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let long: String = match hex.len() {
        3 => hex.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => hex.into(),
        _ => return None,
    };
    let byte = |i: usize| u8::from_str_radix(&long[i..i + 2], 16).ok();
    let a = if long.len() == 8 { byte(6)? } else { 255 };
    Some(Color::from_rgba8(
        byte(0)?,
        byte(2)?,
        byte(4)?,
        f32::from(a) / 255.0,
    ))
}

pub(super) fn opt_colour<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Color>, D::Error> {
    let s = String::deserialize(d)?;
    parse_colour(&s)
        .map(Some)
        .ok_or_else(|| serde::de::Error::custom(format!("\"{s}\" isn’t a colour like #rrggbb")))
}

impl CustomTheme {
    pub fn parse(source: &str) -> Result<Self, String> {
        toml::from_str(source).map_err(|e: toml::de::Error| {
            let line = e
                .span()
                .map(|s| source[..s.start.min(source.len())].matches('\n').count() + 1);
            match line {
                Some(line) => format!("line {line}: {}", e.message()),
                None => e.message().to_string(),
            }
        })
    }

    /// The colours on screen for artwork whose seed colour is `art` (`None` before any).
    pub fn palette(&self, art: Option<Rgb>) -> Palette {
        let byte = |v: f32| (v * 255.0).round() as u8;
        let seed = self
            .seed
            .map(|c| Rgb {
                red: byte(c.r),
                green: byte(c.g),
                blue: byte(c.b),
            })
            .or(art);
        let mut p = match self.mode {
            Mode::Dark => seed.map_or_else(Palette::default, palette_from_seed),
            Mode::Light => light_palette_from_seed(seed.unwrap_or(DEFAULT_SEED)),
        };
        self.colors.apply(&mut p);
        p.look = self.style.look();
        p.look.controls = self.controls;
        if let Some(opacity) = self.panel_opacity {
            p.panel_opacity = opacity.clamp(0.0, 1.0);
        }
        p
    }

    /// Whether the blurred artwork shows behind the window. Off by default on light themes,
    /// where the dimmed backdrop only muddies them.
    pub fn backdrop(&self) -> bool {
        self.backdrop.unwrap_or(self.mode == Mode::Dark)
    }
}

/// One file in the themes folder, as Settings lists it.
#[derive(Clone, Debug)]
pub struct Entry {
    /// The file stem; what the settings remember.
    pub id: String,
    pub name: String,
    pub error: Option<String>,
}

/// The themes folder and the theme in use.
pub struct Themes {
    pub dir: PathBuf,
    pub list: Vec<Entry>,
    /// The seed colour of the artwork on screen.
    pub art_seed: Option<Rgb>,
    active: Option<(String, CustomTheme)>,
    /// A font the theme in use names that couldn't be found.
    pub font_problem: Option<String>,
}

impl Themes {
    pub fn new(dir: PathBuf) -> Self {
        Themes {
            dir,
            list: Vec::new(),
            art_seed: None,
            active: None,
            font_problem: None,
        }
    }

    /// Reads the folder and switches to `selected`. A selected theme that stops parsing (it is
    /// being edited) keeps its last good version on screen.
    pub fn reload(&mut self, selected: &str) {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "toml") && p.is_file())
            .collect();
        files.sort();

        let previous = self.active.take().filter(|(id, _)| id == selected);
        self.list.clear();
        for path in files {
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let parsed = std::fs::read_to_string(&path)
                .map_err(|e| e.to_string())
                .and_then(|s| CustomTheme::parse(&s));
            let (theme, error) = match parsed {
                Ok(theme) => (Some(theme), None),
                Err(e) => (None, Some(e)),
            };
            let name = theme
                .as_ref()
                .and_then(|t| t.name.clone())
                .unwrap_or_else(|| id.to_string());
            if id == selected {
                self.active = theme
                    .map(|t| (id.to_string(), t))
                    .or_else(|| previous.clone());
            }
            self.list.push(Entry {
                id: id.to_string(),
                name,
                error,
            });
        }
    }

    pub fn layout(&self) -> Layout {
        self.active
            .as_ref()
            .map_or_else(Layout::default, |(_, t)| t.layout.clamped())
    }

    pub fn items(&self) -> Items {
        self.active
            .as_ref()
            .map_or_else(Items::default, |(_, t)| t.items.clone().cleaned())
    }

    /// Puts the theme's sizes in force; `true` when text now measures differently.
    pub fn apply_sizes(&self) -> bool {
        sizes::apply(
            self.active
                .as_ref()
                .map_or_else(Sizes::default, |(_, t)| t.sizes),
        )
    }

    /// Switches the fonts to the theme's; `true` when text now measures differently.
    pub fn apply_fonts(&mut self) -> bool {
        let choice = self
            .active
            .as_ref()
            .map_or_else(fonts::Choice::default, |(_, t)| t.font.clone());
        let (changed, problem) = fonts::apply(&choice, &self.dir);
        self.font_problem = problem;
        changed
    }

    pub fn palette(&self) -> Palette {
        match &self.active {
            Some((_, theme)) => theme.palette(self.art_seed),
            None => self
                .art_seed
                .map_or_else(Palette::default, palette_from_seed),
        }
    }

    pub fn backdrop(&self) -> bool {
        self.active.as_ref().is_none_or(|(_, t)| t.backdrop())
    }

    /// Writes a new theme holding the colours of `current` and returns its id.
    pub fn create(&self, current: &Palette) -> std::io::Result<String> {
        std::fs::create_dir_all(&self.dir)?;
        let mut n = 1;
        let (id, path) = loop {
            let id = match n {
                1 => "my-theme".to_string(),
                n => format!("my-theme-{n}"),
            };
            let path = self.dir.join(format!("{id}.toml"));
            if !path.exists() {
                break (id, path);
            }
            n += 1;
        };
        std::fs::write(path, template(&id, current))?;
        Ok(id)
    }
}

fn to_hex(c: Color) -> String {
    let [r, g, b, _] = c.into_rgba8();
    format!("#{r:02x}{g:02x}{b:02x}")
}

fn template(name: &str, p: &Palette) -> String {
    let luma = 0.299 * p.surface.r + 0.587 * p.surface.g + 0.114 * p.surface.b;
    let mode = if luma > 0.5 { "light" } else { "dark" };
    let mut out = format!(
        "# A Mosaic theme. Save the file and the window updates.\n\
         # Every line is optional; remove a leading # to try one. All keys: docs/themes.md\n\n\
         name = \"{name}\"\n\
         mode = \"{mode}\"  # \"dark\" or \"light\"\n\n\
         # Colours missing from [colors] are generated from the artwork, or from this colour:\n\
         # seed = \"#6750a4\"\n\n\
         # backdrop = true      # the blurred artwork behind the window\n\
         # panel_opacity = {}  # 0 (clear) to 1 (solid)\n\n\
         # Delete a line to let that colour follow the artwork (or the seed).\n\
         [colors]\n",
        p.panel_opacity
    );
    for (key, color) in entries(p) {
        let _ = writeln!(out, "{key} = \"{}\"", to_hex(color));
    }
    out.push_str(TEMPLATE_REST);
    out
}

const TEMPLATE_REST: &str = r##"
[layout]
# rail = "left"          # "left", "right", "top" or "bottom"
# rail_labels = true
# rail_style = "stacked" # or "list": a sidebar of rows
# player = "bottom"      # "bottom" or "top"
# lyrics = "right"       # "right" or "left"
# gap = 16               # space between panels
# margin = 16            # space around the window
# scale = 1.0            # zoom the whole interface
# titlebar = 40

[font]
# family = "Inter"       # any installed font
# headings = "Georgia"   # page titles
# lyrics = "Georgia"
# files = ["MyFont.ttf"] # font files kept next to this one

[style]
# radius = 1.0           # all corners: 0 is square, 2 is very round
# hover = 1.0            # how strongly things light up under the pointer

# Each surface takes: radius, outline (width, 0 removes it), outline_color, shadow (blur).
[style.panel]
# radius = 28
# outline = 1
# outline_color = "#ffffff20"

[style.card]
# outline = 1

[style.popup]
# shadow = 40

[style.button]
# radius = 20

[style.chip]
# radius = 16

[sizes]
# text = 1.0             # 0.8 to 1.3
# weight = "normal"      # "light", "normal", "medium" or "bold"
# heading = 28           # page titles
# heading_weight = "normal"
# row = 1.0              # track row height
# tile = 1.0             # artwork tiles

[controls.slider]
# thickness = 4
# wave = 3.5             # 0 makes the seek bar straight
# wavelength = 28
# thumb = "pill"         # "pill", "round" or "none"
# thumb_size = 14
# color = "#ff8800"
# track_color = "#404040"

[controls.switch]
# scale = 1.0            # 0.5 to 1.5
# radius = 16
# on = "#ff8800"
# off = "#303030"
# knob_on = "#000000"
# knob_off = "#909090"

[controls.input]
# radius = 12
# outline = 1
# outline_color = "#808080"
# background = "#202020"

[controls.scrollbar]
# width = 10
# radius = 5
# color = "#ffffff40"

# What the rail and the player bar show, in order. Leave something out to hide it.
[items]
# rail = ["home", "library", "queue", "divider", "soundcloud", "spotify", "youtube", "monochrome", "device", "spacer", "settings"]
# player_left = ["cover", "title", "like"]
# player_center = ["shuffle", "previous", "play", "next", "repeat", "seek"]
# player_right = ["video", "tune", "mini", "lyrics", "devices", "volume"]
"##;

/// Fires when something in the themes folder changes (for `Subscription::run_with`).
#[allow(clippy::ptr_arg)] // `Subscription::run_with` passes the data's own type
pub fn watch(dir: &PathBuf) -> impl iced::futures::Stream<Item = ()> {
    use iced::futures::SinkExt;
    use notify::{EventKind, RecursiveMode, Watcher};

    let dir = dir.clone();
    iced::stream::channel(4, async move |mut output| {
        let (tx, mut rx) = tokio::sync::mpsc::channel(1);
        let watcher = start(&dir, move |event: notify::Result<notify::Event>| {
            // Reading the files raises access events; reacting to those would never settle.
            if event.is_ok_and(|e| !matches!(e.kind, EventKind::Access(_))) {
                // A full channel already has a reload on the way.
                let _ = tx.try_send(());
            }
        });
        fn start(
            dir: &Path,
            handler: impl notify::EventHandler,
        ) -> notify::Result<notify::RecommendedWatcher> {
            std::fs::create_dir_all(dir)?;
            let mut watcher = notify::recommended_watcher(handler)?;
            watcher.watch(dir, RecursiveMode::NonRecursive)?;
            Ok(watcher)
        }
        let _watcher = match watcher {
            Ok(w) => w,
            Err(e) => {
                tracing::warn!("not watching the themes folder: {e}");
                return std::future::pending::<()>().await;
            }
        };
        while rx.recv().await.is_some() {
            // Editors save in several steps (truncate, write, rename); let them finish.
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            while rx.try_recv().is_ok() {}
            if output.send(()).await.is_err() {
                break;
            }
        }
    })
}

#[cfg(test)]
#[path = "../../tests/unit/theme/custom.rs"]
mod tests;
