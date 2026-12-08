use super::*;

fn appear(kind: Kind) -> Appear<'static, ()> {
    Appear {
        content: Element::new(iced::widget::Space::new()),
        kind,
        group: 0,
        key: 0,
        delay: Duration::ZERO,
    }
}

#[test]
fn at_rest_nothing_is_transformed() {
    let r = Rectangle::new(iced::Point::new(10.0, 10.0), Size::new(100.0, 50.0));
    for kind in [
        Kind::Enter {
            rise: 16,
            scale: true,
        },
        Kind::Pop,
    ] {
        assert!(appear(kind).transformation(1.0, r).is_none());
    }
}

#[test]
fn entering_starts_low_and_small_and_pops_return_to_size() {
    let r = Rectangle::new(iced::Point::new(0.0, 0.0), Size::new(100.0, 100.0));
    let enter = appear(Kind::Enter {
        rise: 16,
        scale: true,
    });
    let start = enter.transformation(0.0, r).unwrap();
    // The centre moves down by the rise; the scale is 96 %.
    let c = iced::Point::new(50.0, 50.0) * start;
    assert!((c.y - 66.0).abs() < 0.01, "{c:?}");
    assert!((start.scale_factor() - 0.96).abs() < 0.001);
    let pop = appear(Kind::Pop);
    assert!((pop.transformation(0.0, r).unwrap().scale_factor() - 1.0).abs() < 0.001);
    assert!(pop.transformation(0.5, r).unwrap().scale_factor() > 1.1);
}

#[test]
fn keys_are_stable() {
    assert_eq!(key_of(("a", 1)), key_of(("a", 1)));
    assert_ne!(key_of(("a", 1)), key_of(("a", 2)));
}
