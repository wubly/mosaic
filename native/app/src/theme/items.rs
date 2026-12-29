//! Which things the rail and the player bar show, and in what order.

use std::sync::Mutex;

use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RailItem {
    Home,
    Library,
    Queue,
    SoundCloud,
    Spotify,
    YouTube,
    Monochrome,
    Device,
    Settings,
    /// A short line between groups.
    Divider,
    /// Pushes what follows to the far end.
    Spacer,
    /// A section title, written `"#title"`. Only an upright rail shows it.
    Heading(&'static str),
}

// By hand: a derived impl would tie the input's lifetime to the heading's `'static`.
impl<'de> Deserialize<'de> for RailItem {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        RailItem::try_from(String::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

impl TryFrom<String> for RailItem {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        Ok(match name.as_str() {
            "home" => RailItem::Home,
            "library" => RailItem::Library,
            "queue" => RailItem::Queue,
            "soundcloud" => RailItem::SoundCloud,
            "spotify" => RailItem::Spotify,
            "youtube" => RailItem::YouTube,
            "monochrome" => RailItem::Monochrome,
            "device" => RailItem::Device,
            "settings" => RailItem::Settings,
            "divider" => RailItem::Divider,
            "spacer" => RailItem::Spacer,
            other => match other.strip_prefix('#') {
                Some(title) => RailItem::Heading(intern(title)),
                None => return Err(format!("“{other}” isn’t a rail item")),
            },
        })
    }
}

/// Each distinct heading is leaked once, so the items stay `Copy`.
fn intern(title: &str) -> &'static str {
    static NAMES: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
    let Ok(mut names) = NAMES.lock() else {
        return "";
    };
    if let Some(known) = names.iter().find(|n| **n == title) {
        return known;
    }
    let leaked: &'static str = Box::leak(title.to_owned().into_boxed_str());
    names.push(leaked);
    leaked
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BarItem {
    Cover,
    Title,
    Like,
    Shuffle,
    Previous,
    Play,
    Next,
    Repeat,
    /// The seek bar; it takes its own line under its zone's buttons.
    Seek,
    Video,
    Tune,
    Mini,
    Lyrics,
    Devices,
    Volume,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Items {
    pub rail: Vec<RailItem>,
    pub player_left: Vec<BarItem>,
    pub player_center: Vec<BarItem>,
    pub player_right: Vec<BarItem>,
}

impl Default for Items {
    fn default() -> Self {
        use BarItem as B;
        use RailItem as R;
        Items {
            rail: vec![
                R::Home,
                R::Library,
                R::Queue,
                R::Divider,
                R::SoundCloud,
                R::Spotify,
                R::YouTube,
                R::Monochrome,
                R::Device,
                R::Spacer,
                R::Settings,
            ],
            player_left: vec![B::Cover, B::Title, B::Like],
            player_center: vec![
                B::Shuffle,
                B::Previous,
                B::Play,
                B::Next,
                B::Repeat,
                B::Seek,
            ],
            player_right: vec![B::Video, B::Tune, B::Mini, B::Lyrics, B::Devices, B::Volume],
        }
    }
}

impl Items {
    /// Settings is how you get back out of a theme, so the rail always has it. Repeats are
    /// dropped: a control shown twice would share its animation state.
    pub fn cleaned(mut self) -> Self {
        let mut seen = Vec::new();
        self.rail.retain(|i| {
            let keep = *i == RailItem::Divider || !seen.contains(i);
            seen.push(*i);
            keep
        });
        if !self.rail.contains(&RailItem::Settings) {
            if !self.rail.contains(&RailItem::Spacer) {
                self.rail.push(RailItem::Spacer);
            }
            self.rail.push(RailItem::Settings);
        }
        let mut seen = Vec::new();
        for zone in [
            &mut self.player_left,
            &mut self.player_center,
            &mut self.player_right,
        ] {
            zone.retain(|i| {
                let keep = !seen.contains(i);
                seen.push(*i);
                keep
            });
        }
        self
    }
}
