//! Embeds the icon, version info and an `asInvoker` manifest into `mosaic-setup.exe`.
//!
//! The manifest matters: without one, Windows' installer detection sees "setup" in the file name
//! and asks for admin rights, although Mosaic installs per user and must not elevate (the in-app
//! updater runs this silently).

fn main() {
    println!("cargo:rerun-if-changed=../assets/icon.ico");
    println!("cargo:rerun-if-changed=setup.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../assets/icon.ico")
        .set_manifest_file("setup.manifest")
        .set("ProductName", "Mosaic")
        .set("FileDescription", "Mosaic Setup")
        .set("CompanyName", "Mosaic")
        .set("OriginalFilename", "mosaic-setup.exe");
    if let Err(e) = res.compile() {
        println!("cargo:warning=couldn't embed the Windows resources: {e}");
    }
}
