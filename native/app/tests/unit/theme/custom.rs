use super::*;

const ART: Rgb = Rgb {
    red: 200,
    green: 30,
    blue: 40,
};

#[test]
fn listed_colours_override_and_the_rest_follow_the_artwork() {
    let t = CustomTheme::parse("[colors]\nprimary = \"#0f0\"").unwrap();
    let p = t.palette(Some(ART));
    assert_eq!(p.primary, Color::from_rgb8(0, 255, 0));
    assert_eq!(p.surface, palette_from_seed(ART).surface);
    assert!(t.backdrop());
}

#[test]
fn light_mode_with_its_own_seed_ignores_the_artwork() {
    let t =
        CustomTheme::parse("mode = \"light\"\nseed = \"#3366ff\"\npanel_opacity = 3.0").unwrap();
    let p = t.palette(Some(ART));
    assert!(p.surface.r > 0.9 && p.on_surface.r < 0.2);
    assert_eq!(p.primary, t.palette(None).primary);
    assert_eq!(p.panel_opacity, 1.0);
    assert!(!t.backdrop());
}

#[test]
fn mistakes_are_reported_with_their_line() {
    let e = CustomTheme::parse("name = \"x\"\n[colors]\nprimry = \"#fff\"").unwrap_err();
    assert!(e.starts_with("line 3") && e.contains("primry"), "{e}");
    for bad in ["red", "#12", "#gggggg", "#ééé"] {
        assert!(parse_colour(bad).is_none(), "{bad}");
    }
    assert_eq!(parse_colour("#00000080").unwrap().a, 128.0 / 255.0);
}

#[test]
fn a_new_theme_reads_back_and_a_broken_edit_keeps_the_last_good_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut themes = Themes::new(dir.path().join("themes"));
    let current = palette_from_seed(ART);
    let id = themes.create(&current).unwrap();
    assert_eq!(id, "my-theme");
    assert_eq!(themes.create(&current).unwrap(), "my-theme-2");

    assert_eq!(id, "my-theme");
    themes.reload(&id);
    assert_eq!(themes.list.len(), 2);
    assert!(themes.list.iter().all(|e| e.error.is_none()));
    assert_eq!(to_hex(themes.palette().primary), to_hex(current.primary));

    let path = themes.dir.join(format!("{id}.toml"));
    std::fs::write(&path, "[colors").unwrap();
    themes.reload(&id);
    assert!(themes.list.iter().any(|e| e.id == id && e.error.is_some()));
    assert_eq!(to_hex(themes.palette().primary), to_hex(current.primary));

    std::fs::remove_file(&path).unwrap();
    themes.reload(&id);
    assert_eq!(themes.palette(), Palette::default());
}

#[test]
fn style_and_layout_are_read_and_kept_in_range() {
    let t = CustomTheme::parse(
        "[style]\nradius = 0\n[style.panel]\noutline = 0\n[layout]\nrail = \"top\"\ngap = 900\nscale = 0",
    )
    .unwrap();
    let p = t.palette(None);
    assert_eq!(p.look.radius, 0.0);
    assert_eq!(p.look.panel.outline, Some(0.0));
    let layout = t.layout.clamped();
    assert!(layout.rail_horizontal());
    assert_eq!((layout.gap, layout.scale), (48.0, 0.6));
}

#[test]
fn every_commented_option_in_a_new_theme_is_valid() {
    let all: String = template("x", &Palette::default())
        .lines()
        .map(|l| match l.strip_prefix("# ") {
            Some(rest) if rest.contains(" = ") => format!("{rest}\n"),
            _ => format!("{l}\n"),
        })
        .collect();
    CustomTheme::parse(&all).unwrap();
}

#[test]
fn controls_sizes_and_items_are_read() {
    let t = CustomTheme::parse(
        "[controls.slider]\nwave = 0\nthumb = \"round\"\n[sizes]\nweight = \"bold\"\n[items]\nrail = [\"home\", \"home\"]\nplayer_right = []",
    )
    .unwrap();
    assert_eq!(t.palette(None).look.controls.slider.wave, 0.0);
    let items = t.items.clone().cleaned();
    use crate::theme::items::RailItem as R;
    // Settings stays reachable, at the far end.
    assert_eq!(items.rail, [R::Home, R::Spacer, R::Settings]);
    assert!(items.player_right.is_empty());
    assert_eq!(items.player_left, Items::default().player_left);
}

#[test]
fn the_bundled_themes_parse() {
    let t = CustomTheme::parse(include_str!("../../../../../docs/themes/velocity.toml")).unwrap();
    use crate::theme::items::RailItem as R;
    assert_eq!(t.items.rail[0], R::Heading("listen"));
    assert!(t.layout.rail_list());
}
