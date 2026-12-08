use super::*;

#[test]
fn output_is_a_blurred_square_of_the_artwork_colour() {
    let art = RgbaImage::from_pixel(200, 200, image::Rgba([200, 40, 60, 255]));
    let out = render(&art);
    assert_eq!(out.dimensions(), (LARGE, LARGE));
    let px = out.get_pixel(128, 128).0;
    assert!(px[0] > px[1] && px[0] > px[2], "stays red: {px:?}");
    assert!(
        px[0] >= 200,
        "saturation boosts the dominant channel: {px:?}"
    );
}

#[test]
fn bright_artwork_is_dimmed_but_keeps_its_hue() {
    let art = RgbaImage::from_pixel(200, 200, image::Rgba([240, 200, 40, 255]));
    let px = render(&art).get_pixel(128, 128).0;
    let luma = 0.299 * f32::from(px[0]) + 0.587 * f32::from(px[1]) + 0.114 * f32::from(px[2]);
    assert!(luma <= MAX_LUMA + 2.0, "dimmed: {px:?}");
    assert!(px[0] > px[2] && px[1] > px[2], "still yellow: {px:?}");
}

#[test]
fn saturation_leaves_grey_alone() {
    let mut img = RgbaImage::from_pixel(2, 2, image::Rgba([100, 100, 100, 255]));
    saturate(&mut img, 1.6);
    assert_eq!(img.get_pixel(0, 0).0, [100, 100, 100, 255]);
}
