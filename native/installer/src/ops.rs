//! Installing and uninstalling, independent of the window (the silent modes use them directly).

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{bail, Context, Result};

use crate::payload::Trailer;
use crate::system::{self, Folder, EXE, UNINSTALLER};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What to do with the desktop shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    Create,
    Remove,
    /// Refresh it only if there already is one (silent updates).
    KeepIfPresent,
}

#[derive(Clone, Debug)]
pub struct InstallOptions {
    pub dir: PathBuf,
    pub start_menu: bool,
    pub desktop: Desktop,
    /// Wait for this process (the updating Mosaic) to exit before touching its files.
    pub wait_pid: Option<u32>,
    /// A previous installation somewhere else, cleaned up after a successful install.
    pub previous_dir: Option<PathBuf>,
}

/// The payload inside this executable, if it has one (the uninstaller does not).
pub fn payload() -> Result<Option<Trailer>> {
    let mut f = File::open(std::env::current_exe()?)?;
    Ok(Trailer::read(&mut f)?)
}

pub fn install(opts: &InstallOptions, report: &mut dyn FnMut(&str, f32)) -> Result<()> {
    let me = std::env::current_exe()?;
    let mut setup = File::open(&me).context("opening the setup file")?;
    let Some(trailer) = Trailer::read(&mut setup)? else {
        bail!("this setup file has no Mosaic inside it (was it built with mosaic-pack?)");
    };
    let exe = opts.dir.join(EXE);

    if let Some(pid) = opts.wait_pid {
        report("Waiting for Mosaic to close…", 0.0);
        system::wait_for_pid(pid, Duration::from_secs(20));
    }
    report("Closing Mosaic…", 0.02);
    system::kill_running(&exe)?;

    fs::create_dir_all(&opts.dir).with_context(|| format!("creating {}", opts.dir.display()))?;

    // Unpack next to the old binary, then swap, so a failure leaves the old one working.
    let staged = opts.dir.join("mosaic.exe.new");
    {
        setup.seek(SeekFrom::Start(trailer.stub_len))?;
        let packed = (&mut setup).take(trailer.packed_len);
        let mut dec = zstd::stream::read::Decoder::new(packed)?;
        let mut out = io::BufWriter::new(
            File::create(&staged).with_context(|| format!("writing {}", staged.display()))?,
        );
        let mut buf = vec![0u8; 1 << 20];
        let mut done = 0u64;
        loop {
            let n = dec.read(&mut buf).context("unpacking Mosaic")?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            done += n as u64;
            let f = done as f32 / trailer.unpacked_len.max(1) as f32;
            report("Copying Mosaic…", 0.05 + 0.85 * f.min(1.0));
        }
        out.into_inner().map_err(|e| e.into_error())?.sync_all()?;
        if done != trailer.unpacked_len {
            let _ = fs::remove_file(&staged);
            bail!("the setup file is damaged; download it again");
        }
    }
    replace_file(&staged, &exe)?;

    report("Registering Mosaic…", 0.92);
    write_uninstaller(&me, &trailer, &opts.dir.join(UNINSTALLER))?;
    let size_kib = ((trailer.unpacked_len + trailer.stub_len) / 1024) as u32;
    system::write_registration(&opts.dir, VERSION, size_kib)?;

    report("Creating shortcuts…", 0.96);
    shortcuts(opts, &exe)?;

    if let Some(prev) = &opts.previous_dir {
        if !same_path(prev, &opts.dir) {
            remove_program_files(prev);
        }
    }
    report("Done", 1.0);
    Ok(())
}

fn shortcuts(opts: &InstallOptions, exe: &Path) -> Result<()> {
    // Older installers put the start menu shortcut in a "Mosaic" folder.
    if let Ok(programs) = system::known_folder(Folder::Programs) {
        let folder = programs.join(system::PRODUCT);
        let _ = fs::remove_file(folder.join(format!("{}.lnk", system::PRODUCT)));
        let _ = fs::remove_dir(folder);
    }
    if opts.start_menu {
        system::create_shortcut(&system::start_menu_shortcut()?, exe)?;
    }
    let desktop = system::desktop_shortcut()?;
    match opts.desktop {
        Desktop::Create => system::create_shortcut(&desktop, exe)?,
        Desktop::KeepIfPresent if desktop.exists() => system::create_shortcut(&desktop, exe)?,
        Desktop::KeepIfPresent => {}
        Desktop::Remove => {
            let _ = fs::remove_file(&desktop);
        }
    }
    system::notify_shell();
    Ok(())
}

/// The uninstaller is this executable without the payload.
fn write_uninstaller(me: &Path, trailer: &Trailer, dest: &Path) -> Result<()> {
    let mut src = File::open(me)?.take(trailer.stub_len);
    let tmp = dest.with_extension("exe.new");
    io::copy(&mut src, &mut File::create(&tmp)?)?;
    replace_file(&tmp, dest)
}

/// Renames `from` over `to`, retrying a little while antivirus or the exiting app holds `to`.
fn replace_file(from: &Path, to: &Path) -> Result<()> {
    let mut last = None;
    for _ in 0..20 {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e) => last = Some(e),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let _ = fs::remove_file(from);
    Err(last.unwrap()).with_context(|| format!("replacing {}", to.display()))
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .trim_end_matches(['\\', '/'])
            .to_lowercase()
    };
    norm(a) == norm(b)
}

/// Deletes what the installer put in `dir`, and `dir` itself if that leaves it empty.
fn remove_program_files(dir: &Path) {
    for name in [EXE, UNINSTALLER, "mosaic.exe.new"] {
        let _ = fs::remove_file(dir.join(name));
    }
    let _ = fs::remove_dir(dir);
}

pub fn uninstall(dir: &Path, delete_data: bool, report: &mut dyn FnMut(&str, f32)) -> Result<()> {
    let exe = dir.join(EXE);
    report("Closing Mosaic…", 0.1);
    system::kill_running(&exe)?;

    report("Removing shortcuts…", 0.3);
    for lnk in [system::start_menu_shortcut(), system::desktop_shortcut()]
        .into_iter()
        .flatten()
    {
        let _ = fs::remove_file(lnk);
    }
    system::notify_shell();

    report("Removing Mosaic…", 0.5);
    if exe.exists() {
        let mut result = fs::remove_file(&exe);
        for _ in 0..20 {
            if result.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
            result = fs::remove_file(&exe);
        }
        result.with_context(|| format!("deleting {}", exe.display()))?;
    }
    system::remove_registration();

    if delete_data {
        report("Deleting your library and settings…", 0.7);
        // Where mosaic-core's `Dirs::resolve` puts them on Windows.
        if let Ok(roaming) = system::known_folder(Folder::RoamingAppData) {
            let _ = fs::remove_dir_all(roaming.join("mosaic"));
        }
        if let Ok(local) = system::known_folder(Folder::LocalAppData) {
            let _ = fs::remove_dir_all(local.join("mosaic").join("cache"));
            let _ = fs::remove_dir(local.join("mosaic"));
        }
    }
    remove_program_files(dir);
    report("Done", 1.0);
    Ok(())
}

/// Compares dotted version numbers (`0.7.1` vs `0.10.0`); pre-release tags are ignored.
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| -> Vec<u64> {
        v.split(['-', '+'])
            .next()
            .unwrap_or("")
            .split('.')
            .map(|p| p.trim().parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parts(a), parts(b));
    for i in 0..a.len().max(b.len()) {
        let o = a.get(i).unwrap_or(&0).cmp(b.get(i).unwrap_or(&0));
        if o.is_ne() {
            return o;
        }
    }
    std::cmp::Ordering::Equal
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering::*;

    #[test]
    fn versions() {
        assert_eq!(compare_versions("0.7.1", "0.7.0"), Greater);
        assert_eq!(compare_versions("0.10.0", "0.9.9"), Greater);
        assert_eq!(compare_versions("0.7", "0.7.0"), Equal);
        assert_eq!(compare_versions("0.7.0-beta", "0.7.1"), Less);
    }

    #[test]
    fn paths() {
        assert!(same_path(
            Path::new(r"C:\A\Mosaic\"),
            Path::new(r"c:\a\mosaic")
        ));
        assert!(!same_path(Path::new(r"C:\A"), Path::new(r"C:\B")));
    }
}
