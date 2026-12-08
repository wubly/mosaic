use super::*;

#[test]
fn extensions() {
    assert_eq!(extension_of("https://a/b/c.jpg?x=1"), "jpg");
    assert_eq!(extension_of("https://a/b/c"), "img");
    assert_eq!(extension_of("https://a.b/c"), "img");
}

#[tokio::test]
async fn loads_and_resizes_local_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.png");
    RgbaImage::new(400, 200).save(&path).unwrap();
    let services = Services::new(
        mosaic_core::storage::Dirs::with_root(dir.path()),
        Default::default(),
    )
    .unwrap();
    let img = services
        .load_image(path.to_str().unwrap(), 100)
        .await
        .unwrap();
    assert_eq!((img.width(), img.height()), (100, 50));
    let again = services
        .load_image(path.to_str().unwrap(), 100)
        .await
        .unwrap();
    assert!(Arc::ptr_eq(&img, &again));
    assert!(services.load_image("/nonexistent.png", 100).await.is_err());
}

#[test]
fn big_artwork_is_fitted_through_a_thumbnail() {
    let mut big = RgbaImage::from_pixel(1200, 600, image::Rgba([200, 40, 60, 255]));
    big.put_pixel(0, 0, image::Rgba([0, 0, 0, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    big.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
    let img = decode(bytes.get_ref(), 100).unwrap();
    assert_eq!((img.width(), img.height()), (100, 50));
    let px = img.get_pixel(50, 25).0;
    assert!(px[0] > 190 && px[1] < 50, "keeps the colour: {px:?}");
}
