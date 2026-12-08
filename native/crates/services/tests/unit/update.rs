use super::*;

#[test]
fn compares_versions() {
    assert!(newer("0.5.1", "0.5.0"));
    assert!(newer("v1.0", "0.9.9"));
    assert!(!newer("0.5.0", "0.5.0"));
    assert!(!newer("0.4.9", "0.5.0"));
    assert!(newer("0.5.0.1", "0.5.0"));
    assert!(newer("0.10.0", "0.9.0"));
    assert!(!newer("0.5.0-beta", "0.5.0"));
}

fn assets() -> Vec<ReleaseAsset> {
    [
        "Mosaic-0.7.0-x86_64.AppImage",
        "mosaic_0.7.0_amd64.deb",
        "mosaic-0.7.0-linux-x86_64.tar.gz",
        "Mosaic-0.7.0-windows-x64-setup.exe",
        "Mosaic-0.7.0-windows-x64-portable.exe",
        "Mosaic-0.7.0-macos-universal.dmg",
        "SHA256SUMS.txt",
    ]
    .into_iter()
    .map(|n| ReleaseAsset {
        name: n.into(),
        browser_download_url: format!("https://example.com/dl/{n}"),
        size: 42,
    })
    .collect()
}

#[test]
fn picks_the_platform_asset() {
    let a = assets();
    let pick = |t| pick_asset(&a, t).map(|x| x.name);
    assert_eq!(
        pick(Target::WindowsInstalled).as_deref(),
        Some("Mosaic-0.7.0-windows-x64-setup.exe")
    );
    assert_eq!(
        pick(Target::WindowsPortable).as_deref(),
        Some("Mosaic-0.7.0-windows-x64-portable.exe")
    );
    assert_eq!(
        pick(Target::LinuxAppImage).as_deref(),
        Some("Mosaic-0.7.0-x86_64.AppImage")
    );
    assert_eq!(
        pick(Target::MacOs).as_deref(),
        Some("Mosaic-0.7.0-macos-universal.dmg")
    );
    assert_eq!(pick(Target::Other), None);
    let picked = pick_asset(&a, Target::MacOs).unwrap();
    assert_eq!(picked.size, 42);
    assert_eq!(
        picked.checksums_url.as_deref(),
        Some("https://example.com/dl/SHA256SUMS.txt")
    );
    // A release without the platform's file, or without checksums.
    assert_eq!(pick_asset(&a[1..3], Target::WindowsInstalled), None);
    assert_eq!(
        pick_asset(&a[..1], Target::LinuxAppImage)
            .unwrap()
            .checksums_url,
        None
    );
}

#[test]
fn parses_checksums() {
    let h1 = "a".repeat(64);
    let h2 = "B".repeat(64);
    let text = format!(
        "{h1}  Mosaic-0.7.0-windows-x64-setup.exe\r\n{h2} *mosaic_0.7.0_amd64.deb\n\
         {h1}  ./Mosaic-0.7.0-x86_64.AppImage\nnot a line\nabc  short.bin\n"
    );
    assert_eq!(
        checksum_for(&text, "Mosaic-0.7.0-windows-x64-setup.exe"),
        Some(h1.clone())
    );
    assert_eq!(
        checksum_for(&text, "mosaic_0.7.0_amd64.deb"),
        Some("b".repeat(64))
    );
    assert_eq!(
        checksum_for(&text, "Mosaic-0.7.0-x86_64.AppImage"),
        Some(h1)
    );
    assert_eq!(checksum_for(&text, "short.bin"), None);
    assert_eq!(checksum_for(&text, "missing.exe"), None);
}

#[test]
fn parses_release_json() {
    let json = r#"{"tag_name":"v0.7.0","html_url":"u","body":"b","assets":[
        {"name":"Mosaic-0.7.0-windows-x64-setup.exe","browser_download_url":"https://x/s","size":7,"extra":1}]}"#;
    let r: Release = serde_json::from_str(json).unwrap();
    let a = pick_asset(&r.assets, Target::WindowsInstalled).unwrap();
    assert_eq!((a.url.as_str(), a.size), ("https://x/s", 7));
    // JSON without assets still parses.
    let r: Release = serde_json::from_str(r#"{"tag_name":"v1"}"#).unwrap();
    assert!(r.assets.is_empty());
}
