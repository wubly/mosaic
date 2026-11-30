//! The Windows pieces: known folders, the registry, shortcuts and processes.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, FOLDERID_LocalAppData, FOLDERID_Programs, FOLDERID_RoamingAppData,
    IShellLinkW, SHChangeNotify, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT,
    SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

pub const PRODUCT: &str = "Mosaic";
pub const PUBLISHER: &str = "Mosaic";
pub const EXE: &str = "mosaic.exe";
pub const UNINSTALLER: &str = "uninstall.exe";
/// Same keys as the NSIS installer used, so updates over an NSIS install find it.
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Mosaic";
const PRODUCT_KEY: &str = r"Software\Mosaic\Mosaic";
const PUBLISHER_KEY: &str = r"Software\Mosaic";

pub enum Folder {
    LocalAppData,
    RoamingAppData,
    /// The per-user Start menu "Programs" folder.
    Programs,
    Desktop,
}

pub fn known_folder(folder: Folder) -> Result<PathBuf> {
    let id = match folder {
        Folder::LocalAppData => &FOLDERID_LocalAppData,
        Folder::RoamingAppData => &FOLDERID_RoamingAppData,
        Folder::Programs => &FOLDERID_Programs,
        Folder::Desktop => &FOLDERID_Desktop,
    };
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).context("known folder")?;
        let s = p.to_string();
        CoTaskMemFree(Some(p.0 as *const _));
        Ok(PathBuf::from(s.context("known folder path")?))
    }
}

pub fn default_install_dir() -> PathBuf {
    known_folder(Folder::LocalAppData)
        .map(|d| d.join(PRODUCT))
        .unwrap_or_else(|_| PathBuf::from(r"C:\Mosaic"))
}

pub fn start_menu_shortcut() -> Result<PathBuf> {
    Ok(known_folder(Folder::Programs)?.join(format!("{PRODUCT}.lnk")))
}

pub fn desktop_shortcut() -> Result<PathBuf> {
    Ok(known_folder(Folder::Desktop)?.join(format!("{PRODUCT}.lnk")))
}

/// A previous installation, from the registry.
#[derive(Clone, Debug)]
pub struct Existing {
    pub dir: PathBuf,
    pub version: Option<String>,
}

pub fn existing_install() -> Option<Existing> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let uninstall = hkcu.open_subkey(UNINSTALL_KEY).ok();
    let dir = hkcu
        .open_subkey(PRODUCT_KEY)
        .and_then(|k| k.get_value::<String, _>(""))
        .ok()
        .or_else(|| {
            uninstall
                .as_ref()?
                .get_value::<String, _>("InstallLocation")
                .ok()
        })
        .map(|s| PathBuf::from(s.trim().trim_matches('"')))
        // Leftover keys from a deleted folder are not an installation.
        .filter(|d: &PathBuf| d.join(EXE).is_file())?;
    let version = uninstall.and_then(|k| k.get_value::<String, _>("DisplayVersion").ok());
    Some(Existing { dir, version })
}

pub fn write_registration(dir: &Path, version: &str, size_kib: u32) -> Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (product, _) = hkcu.create_subkey(PRODUCT_KEY)?;
    product.set_value("", &dir.as_os_str())?;

    let exe = dir.join(EXE);
    let uninstaller = dir.join(UNINSTALLER);
    let (k, _) = hkcu.create_subkey(UNINSTALL_KEY)?;
    k.set_value("DisplayName", &PRODUCT)?;
    k.set_value("DisplayIcon", &format!("\"{}\"", exe.display()))?;
    k.set_value("DisplayVersion", &version)?;
    k.set_value("Publisher", &PUBLISHER)?;
    k.set_value("InstallLocation", &format!("\"{}\"", dir.display()))?;
    k.set_value("UninstallString", &format!("\"{}\"", uninstaller.display()))?;
    k.set_value(
        "QuietUninstallString",
        &format!("\"{}\" /S", uninstaller.display()),
    )?;
    k.set_value("NoModify", &1u32)?;
    k.set_value("NoRepair", &1u32)?;
    k.set_value("EstimatedSize", &size_kib)?;
    Ok(())
}

pub fn remove_registration() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(UNINSTALL_KEY);
    let _ = hkcu.delete_subkey_all(PRODUCT_KEY);
    // Only if nothing else of ours is left in it.
    let _ = hkcu.delete_subkey(PUBLISHER_KEY);
}

pub fn create_shortcut(lnk: &Path, target: &Path) -> Result<()> {
    unsafe {
        // Fine if COM is already initialised on this thread.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW =
            CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).context("ShellLink")?;
        link.SetPath(&HSTRING::from(target.as_os_str()))?;
        if let Some(dir) = target.parent() {
            link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        }
        link.SetIconLocation(&HSTRING::from(target.as_os_str()), 0)?;
        link.SetDescription(&HSTRING::from(
            "SoundCloud and your own music in one player",
        ))?;
        let file: IPersistFile = link.cast()?;
        file.Save(&HSTRING::from(lnk.as_os_str()), true)
            .with_context(|| format!("saving {}", lnk.display()))?;
    }
    Ok(())
}

/// Tells Explorer that shortcuts and icons changed.
pub fn notify_shell() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Waits up to `timeout` for process `pid` to exit (the updater passes its own pid).
pub fn wait_for_pid(pid: u32, timeout: Duration) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            let h = Handle(h);
            WaitForSingleObject(h.0, timeout.as_millis() as u32);
        }
    }
}

/// The processes running `exe` (compared by full path, so other copies of Mosaic, a portable
/// one say, are left alone).
fn processes_running(exe: &Path) -> Vec<u32> {
    let want = exe.to_string_lossy().to_lowercase();
    let file_name = exe
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut found = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return found;
        };
        let snap = Handle(snap);
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut ok = Process32FirstW(snap.0, &mut entry).is_ok();
        while ok {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase();
            if name == file_name && image_path(entry.th32ProcessID).as_deref() == Some(&want) {
                found.push(entry.th32ProcessID);
            }
            ok = Process32NextW(snap.0, &mut entry).is_ok();
        }
    }
    found
}

fn image_path(pid: u32) -> Option<String> {
    unsafe {
        let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
            .ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]).to_lowercase())
    }
}

pub fn is_running(exe: &Path) -> bool {
    !processes_running(exe).is_empty()
}

/// Ends every process running `exe` and waits for them to go.
pub fn kill_running(exe: &Path) -> Result<()> {
    for pid in processes_running(exe) {
        unsafe {
            let h = Handle(
                OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid)
                    .context("opening Mosaic to close it")?,
            );
            let _ = TerminateProcess(h.0, 1);
            WaitForSingleObject(h.0, 5000);
        }
    }
    if is_running(exe) {
        anyhow::bail!("Mosaic is still running; close it and try again");
    }
    Ok(())
}

/// Deletes `files`, then the folder `dir` if it is empty, a couple of seconds after this process
/// exits: a running executable (ours, or the `uninstall.exe` waiting on us) cannot be deleted.
pub fn delete_after_exit(files: &[&Path], dir: Option<&Path>) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut script = String::from("/C ping 127.0.0.1 -n 3 >nul");
    for f in files {
        script.push_str(&format!(" & del /f /q \"{}\"", f.display()));
    }
    if let Some(d) = dir {
        script.push_str(&format!(" & rmdir \"{}\"", d.display()));
    }
    let _ = std::process::Command::new("cmd.exe")
        .raw_arg(script)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

/// Starts Mosaic, detached from the installer.
pub fn launch(dir: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    std::process::Command::new(dir.join(EXE))
        .current_dir(dir)
        .creation_flags(DETACHED_PROCESS)
        .spawn()
        .context("starting Mosaic")?;
    Ok(())
}
