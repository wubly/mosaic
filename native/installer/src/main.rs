//! Mosaic Setup: the Windows installer, and (as `uninstall.exe`) the uninstaller.
//!
//! It accepts the switches the old NSIS installer did, which the in-app updater relies on:
//!
//! * `/S` silent, `/P` passive (progress window only, no questions)
//! * `/R` start Mosaic after a silent or passive install
//! * `/NS` no shortcuts in silent/passive mode, `/DESKTOP` create the desktop one
//! * `/WAIT=<pid>` wait up to 20 s for that process to exit first
//! * `/D=<dir>` install directory, last and unquoted
//! * `/UNINSTALL` uninstall (implied when the file is called `uninstall.exe`)

#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
mod ops;
#[allow(dead_code)]
mod payload;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod ui;

#[cfg(not(windows))]
fn main() {
    eprintln!("mosaic-setup only runs on Windows");
    std::process::exit(1);
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    let args = Args::parse();
    let result = if args.uninstall {
        match relocate_uninstaller(&args) {
            Relocated::Exit(code) => return code,
            Relocated::Here(dir) => run_uninstall(&args, dir),
        }
    } else {
        run_install(&args)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log_error(&e);
            if !args.silent && !args.passive {
                // The window shows errors itself; this is for failures before or outside it.
                let _ = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Error)
                    .set_title("Mosaic Setup")
                    .set_description(format!("{e:#}"))
                    .show();
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
#[derive(Clone, Debug, Default)]
pub struct Args {
    pub silent: bool,
    pub passive: bool,
    pub run_after: bool,
    pub no_shortcuts: bool,
    pub desktop: bool,
    pub wait_pid: Option<u32>,
    pub dir: Option<std::path::PathBuf>,
    pub uninstall: bool,
    /// Set on the temporary copy the uninstaller runs from.
    pub uninstall_dir: Option<std::path::PathBuf>,
}

#[cfg(windows)]
impl Args {
    fn parse() -> Args {
        let mut args = Args::default();
        // `/D=` takes the rest of the raw command line, spaces and all (NSIS convention).
        let raw = std::env::args().skip(1).collect::<Vec<_>>();
        let mut iter = raw.iter();
        while let Some(a) = iter.next() {
            let upper = a.to_ascii_uppercase();
            match upper.as_str() {
                "/S" => args.silent = true,
                "/P" => args.passive = true,
                "/R" => args.run_after = true,
                "/NS" => args.no_shortcuts = true,
                "/DESKTOP" => args.desktop = true,
                "/UNINSTALL" => args.uninstall = true,
                _ if upper.starts_with("/WAIT=") => args.wait_pid = a[6..].parse().ok(),
                _ if upper.starts_with("/UNINSTALL-DIR=") => {
                    args.uninstall = true;
                    args.uninstall_dir = Some(a[15..].trim_matches('"').into());
                }
                _ if upper.starts_with("/D=") => {
                    let mut dir = a[3..].to_string();
                    for rest in iter.by_ref() {
                        dir.push(' ');
                        dir.push_str(rest);
                    }
                    let dir = dir.trim().trim_matches('"');
                    if !dir.is_empty() {
                        args.dir = Some(dir.into());
                    }
                }
                _ => {}
            }
        }
        let me = std::env::current_exe().ok();
        if me
            .as_deref()
            .and_then(|p| p.file_stem())
            .is_some_and(|s| s.eq_ignore_ascii_case("uninstall"))
        {
            args.uninstall = true;
        }
        args
    }

    fn unattended(&self) -> bool {
        self.silent || self.passive
    }
}

#[cfg(windows)]
fn run_install(args: &Args) -> anyhow::Result<()> {
    use ops::{Desktop, InstallOptions};

    let existing = system::existing_install();
    let dir = args
        .dir
        .clone()
        .or_else(|| existing.as_ref().map(|e| e.dir.clone()))
        .unwrap_or_else(system::default_install_dir);
    if ops::payload()?.is_none() {
        anyhow::bail!("this setup file has no Mosaic inside it (was it built with mosaic-pack?)");
    }

    if args.unattended() {
        let opts = InstallOptions {
            dir: dir.clone(),
            start_menu: !args.no_shortcuts,
            desktop: match (args.no_shortcuts, args.desktop) {
                (true, _) => Desktop::KeepIfPresent,
                (false, true) => Desktop::Create,
                (false, false) => Desktop::KeepIfPresent,
            },
            wait_pid: args.wait_pid,
            previous_dir: existing.map(|e| e.dir),
        };
        if args.silent {
            ops::install(&opts, &mut |_, _| {})?;
            if args.run_after {
                system::launch(&dir)?;
            }
            return Ok(());
        }
        return ui::run(ui::Start::PassiveInstall {
            opts,
            launch: args.run_after,
        });
    }
    ui::run(ui::Start::Install { dir, existing })
}

#[cfg(windows)]
enum Relocated {
    Exit(std::process::ExitCode),
    Here(std::path::PathBuf),
}

/// `uninstall.exe` cannot delete itself or its folder while it runs, so it copies itself to
/// the temp folder, runs the copy and exits; the copy deletes itself when done.
#[cfg(windows)]
fn relocate_uninstaller(args: &Args) -> Relocated {
    use std::process::ExitCode;

    if let Some(dir) = &args.uninstall_dir {
        return Relocated::Here(dir.clone());
    }
    let Ok(me) = std::env::current_exe() else {
        return Relocated::Exit(ExitCode::FAILURE);
    };
    let dir = args
        .dir
        .clone()
        .or_else(|| me.parent().map(Into::into))
        .unwrap_or_default();
    let copy = std::env::temp_dir().join(format!("mosaic-uninstall-{}.exe", std::process::id()));
    if std::fs::copy(&me, &copy).is_err() {
        // Uninstall from here; only the uninstaller itself will be left behind.
        return Relocated::Here(dir);
    }
    let mut cmd = std::process::Command::new(&copy);
    cmd.arg(format!("/UNINSTALL-DIR={}", dir.display()));
    if args.silent {
        cmd.arg("/S");
    }
    if args.passive {
        cmd.arg("/P");
    }
    match cmd.spawn() {
        Ok(mut child) if args.unattended() => {
            // Scripts expect the uninstall to be finished when we return.
            let ok = child.wait().map(|s| s.success()).unwrap_or(false);
            Relocated::Exit(if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        Ok(_) => Relocated::Exit(ExitCode::SUCCESS),
        Err(_) => {
            let _ = std::fs::remove_file(&copy);
            Relocated::Here(dir)
        }
    }
}

#[cfg(windows)]
fn run_uninstall(args: &Args, dir: std::path::PathBuf) -> anyhow::Result<()> {
    let result = if args.silent {
        ops::uninstall(&dir, false, &mut |_, _| {})
    } else {
        ui::run(ui::Start::Uninstall {
            dir: dir.clone(),
            passive: args.passive,
        })
    };
    if args.uninstall_dir.is_some() {
        if let Ok(me) = std::env::current_exe() {
            // In silent mode the original uninstall.exe waits for us, so it is still locked;
            // it goes, with its folder, once both of us have exited.
            let original = dir.join(system::UNINSTALLER);
            let leftover = result.is_ok() && original.exists();
            let mut files = vec![me.as_path()];
            if leftover {
                files.push(&original);
            }
            system::delete_after_exit(&files, leftover.then_some(dir.as_path()));
        }
    }
    result
}

/// Unattended runs have nowhere to show errors, so they go to `%TEMP%\mosaic-setup.log`.
#[cfg(windows)]
fn log_error(e: &anyhow::Error) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(std::env::temp_dir().join("mosaic-setup.log"))
    {
        let _ = writeln!(f, "mosaic-setup {}: {e:#}", env!("CARGO_PKG_VERSION"));
    }
}
