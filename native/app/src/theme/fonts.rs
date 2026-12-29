//! Fonts a theme picks, switched while running.
//!
//! All ordinary text is drawn in iced's default sans-serif, so pointing that family somewhere
//! else restyles the whole window. Bumping the font system's version makes text reshape.

use std::borrow::Cow;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use iced::font::{Family, Weight};
use iced::Font;
use iced_graphics::text::font_system;
use serde::Deserialize;

pub const BUNDLED: &str = "Roboto Flex";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Choice {
    /// The family for the whole interface.
    pub family: Option<String>,
    /// Page titles.
    pub headings: Option<String>,
    pub lyrics: Option<String>,
    /// Font files to load, relative to the themes folder.
    pub files: Vec<String>,
}

struct State {
    family: Option<String>,
    headings: Option<&'static str>,
    lyrics: Option<&'static str>,
    loaded: Vec<(PathBuf, SystemTime)>,
    names: Option<HashSet<&'static str>>,
}

static STATE: Mutex<State> = Mutex::new(State {
    family: None,
    headings: None,
    lyrics: None,
    loaded: Vec::new(),
    names: None,
});

/// `Font` wants a `&'static str`; each distinct name is leaked once.
fn intern(names: &mut Option<HashSet<&'static str>>, name: &str) -> &'static str {
    let names = names.get_or_insert_default();
    if let Some(known) = names.get(name) {
        return known;
    }
    let leaked: &'static str = Box::leak(name.to_owned().into_boxed_str());
    names.insert(leaked);
    leaked
}

/// The font for page titles.
pub fn headings() -> Font {
    named(STATE.lock().ok().and_then(|s| s.headings), Weight::Normal)
}

/// The font for lyric lines.
pub fn lyrics(weight: Weight) -> Font {
    named(STATE.lock().ok().and_then(|s| s.lyrics), weight)
}

fn named(name: Option<&'static str>, weight: Weight) -> Font {
    Font {
        family: name.map_or(Family::SansSerif, Family::Name),
        weight,
        ..Font::DEFAULT
    }
}

/// Switches to `choice`. Returns whether text now measures differently, and what couldn't be
/// found.
pub fn apply(choice: &Choice, dir: &Path) -> (bool, Option<String>) {
    let Ok(mut state) = STATE.lock() else {
        return (false, None);
    };
    let Ok(mut fonts) = font_system().write() else {
        return (false, None);
    };
    let mut problem = None;
    let mut changed = false;
    for file in &choice.files {
        let path = dir.join(file);
        let read = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .and_then(|at| {
                let key = (path.clone(), at);
                if !state.loaded.contains(&key) {
                    fonts.load_font(Cow::Owned(std::fs::read(&path)?));
                    state.loaded.push(key);
                    changed = true;
                }
                Ok(())
            });
        if let Err(e) = read {
            problem = Some(format!("font file {file}: {e}"));
        }
    }

    // The bundled font is loaded by the runtime itself, so it needn't be looked for.
    let mut check = |name: &String| {
        let found = name == BUNDLED
            || fonts
                .raw()
                .db()
                .faces()
                .any(|f| f.families.iter().any(|(family, _)| family == name));
        if !found {
            problem = Some(format!("no font called “{name}” is installed"));
        }
        found
    };
    let family = choice.family.clone().filter(&mut check);
    let headings = choice.headings.clone().filter(&mut check);
    let lyrics = choice.lyrics.clone().filter(&mut check);

    let headings = headings.map(|n| intern(&mut state.names, &n));
    let lyrics = lyrics.map(|n| intern(&mut state.names, &n));
    let family = family.unwrap_or_else(|| BUNDLED.to_string());
    changed |= state.family.as_ref() != Some(&family)
        || state.headings != headings
        || state.lyrics != lyrics;
    if changed {
        fonts.raw().db_mut().set_sans_serif_family(family.clone());
        // Loading nothing still bumps the version, which is what makes text reshape.
        fonts.load_font(Cow::Owned(Vec::new()));
        state.family = Some(family);
        state.headings = headings;
        state.lyrics = lyrics;
    }
    (changed, problem)
}
