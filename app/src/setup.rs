use crate::kit::Kit;
use crate::update::{FILE, MINE, number, swap};
use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegDeleteTreeW, RegSetKeyValueW};

const PAYLOAD: &[u8] = include_bytes!("../payload.zip");
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\DuckyProbe";
const LOADER: &[u8] = include_bytes!("../loader/WebView2Loader.dll");
const LINK: &str = "DuckyProbe.lnk";

pub fn usual_dir() -> PathBuf {
    dirs::data_local_dir().unwrap_or_else(|| ".".into()).join(r"Programs\DuckyProbe")
}

fn wide(text: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

pub fn free_gb(dir: &Path) -> u64 {
    let there = dir.ancestors().find(|p| p.exists()).unwrap_or(Path::new(r"C:\"));
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(wide(there).as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) };
    free >> 30
}

pub fn installed(dir: &Path, mine: &str) -> Option<PathBuf> {
    let there = number(&std::fs::read_to_string(dir.join("version.txt")).ok()?)?;
    let exe = dir.join(FILE);
    (there >= number(mine)? && ["compose.yml", "files.txt"].iter().all(|f| dir.join(f).exists()) && exe.exists()).then_some(exe)
}

pub fn unpack(dir: &Path) -> Result<(), String> {
    let mark = dir.join("version.txt");
    if std::fs::read_to_string(&mark).is_ok_and(|t| t.trim() == MINE) {
        return Ok(());
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(PAYLOAD)).map_err(|e| e.to_string())?;
    let mut names = BTreeSet::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(name) = f.enclosed_name() else { continue };
        if f.is_dir() {
            continue;
        }
        let to = dir.join(&name);
        std::fs::create_dir_all(to.parent().unwrap_or(dir)).map_err(|e| e.to_string())?;
        let mut data = Vec::new();
        f.read_to_end(&mut data).map_err(|e| e.to_string())?;
        std::fs::write(&to, data).map_err(|e| format!("{}: {e}", to.display()))?;
        names.insert(name.to_string_lossy().replace('/', "\\"));
    }
    if !std::fs::read(loader(dir)).is_ok_and(|d| d == LOADER) {
        std::fs::write(loader(dir), LOADER).map_err(|e| e.to_string())?;
    }
    names.insert("WebView2Loader.dll".into());
    for gone in listed(dir).difference(&names) {
        let _ = std::fs::remove_file(dir.join(gone));
    }
    std::fs::write(dir.join("files.txt"), names.into_iter().collect::<Vec<_>>().join("\r\n")).map_err(|e| e.to_string())?;
    std::fs::write(&mark, MINE).map_err(|e| e.to_string())
}

fn loader(dir: &Path) -> PathBuf {
    dir.join("WebView2Loader.dll")
}

pub fn load_web_view(dir: &Path) -> bool {
    !unsafe { windows_sys::Win32::System::LibraryLoader::LoadLibraryW(wide(loader(dir)).as_ptr()) }.is_null()
}

fn listed(dir: &Path) -> BTreeSet<String> {
    let safe = |l: &str| !l.is_empty() && !l.contains("..") && !l.contains(':') && !l.starts_with(['\\', '/']);
    std::fs::read_to_string(dir.join("files.txt")).unwrap_or_default().lines().map(str::trim).filter(|l| safe(l)).map(String::from).collect()
}

fn start_menu() -> Option<PathBuf> {
    Some(dirs::data_dir()?.join(r"Microsoft\Windows\Start Menu\Programs").join(LINK))
}

fn desktop() -> Option<PathBuf> {
    Some(dirs::desktop_dir()?.join(LINK))
}

fn link(at: Option<PathBuf>, exe: &Path) {
    let Some(at) = at else { return };
    if let Ok(mut l) = mslnk::ShellLink::new(exe) {
        l.set_working_dir(exe.parent().map(|p| p.to_string_lossy().into_owned()));
        let _ = l.create_lnk(at);
    }
}

pub fn install(dir: &Path, icon: bool) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let me = std::env::current_exe().and_then(std::fs::read).map_err(|e| e.to_string())?;
    swap(&me, dir)?;
    unpack(dir)?;
    let exe = dir.join(FILE);
    link(start_menu(), &exe);
    if icon {
        link(desktop(), &exe);
    }
    let q = format!("\"{}\"", exe.display());
    for (k, v) in [
        ("DisplayName", "DuckyProbe".to_string()),
        ("DisplayVersion", MINE.trim_start_matches('v').to_string()),
        ("DisplayIcon", exe.display().to_string()),
        ("Publisher", "BananaSpaGetti".into()),
        ("InstallLocation", dir.display().to_string()),
        ("UninstallString", format!("{q} --uninstall")),
        ("URLInfoAbout", "https://github.com/BananaSpaGetti/duckyprobe".into()),
    ] {
        let data = wide(v);
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(UNINSTALL).as_ptr(), wide(k).as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) };
    }
    let one = 1u32;
    for k in ["NoModify", "NoRepair"] {
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(UNINSTALL).as_ptr(), wide(k).as_ptr(), REG_DWORD, (&raw const one).cast(), 4) };
    }
    Ok(())
}

pub fn remove(kit: &Kit, data_too: bool) -> Result<(), String> {
    let dir = &kit.dir;
    if dir.join("compose.yml").exists() && crate::kit::docker_exe().is_some() {
        let r = if data_too { kit.compose(&["down", "-v", "--rmi", "all"]) } else { kit.compose(&["down"]) };
        if !r.ok {
            return Err("Docker Desktop must be running to remove DuckyProbe. Open it, then try again.".into());
        }
    }
    for l in [start_menu(), desktop()].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(UNINSTALL).as_ptr()) };
    let own = ["files.txt", "version.txt", "settings.json", "install.log", ".env", "DuckyProbe.old", "DuckyProbe.new"];
    let files = listed(dir);
    let pages = dir.join("web");
    for _ in 0..10 {
        if !pages.join("EBWebView").exists() || std::fs::remove_dir_all(&pages).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    for f in files.iter().map(String::as_str).chain(own) {
        let _ = std::fs::remove_file(dir.join(f));
    }
    for d in files.iter().filter_map(|f| Path::new(f).parent()).filter(|p| !p.as_os_str().is_empty()).collect::<BTreeSet<_>>().into_iter().rev() {
        let _ = std::fs::remove_dir(dir.join(d));
    }
    Ok(())
}

pub fn remove_self(dir: &Path) {
    let line = format!("/d /c ping -n 3 127.0.0.1 >nul & del \"{}\" & rmdir \"{}\"", dir.join(FILE).display(), dir.display());
    let _ = std::process::Command::new("cmd").raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(0x0800_0000).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_downloaded_file_opens_what_is_installed_unless_it_is_newer() {
        let d = std::env::temp_dir().join(format!("dp-there-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(installed(&d, "v2.1.03 beta").is_none());
        for f in ["compose.yml", "files.txt", FILE] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        for (there, opens) in [("v2.1.02 beta", false), ("v2.1.03 beta", true), ("v2.1.04", true), ("", false)] {
            std::fs::write(d.join("version.txt"), there).unwrap();
            assert_eq!(installed(&d, "v2.1.03 beta").is_some(), opens, "{there}");
        }
        std::fs::remove_file(d.join(FILE)).unwrap();
        assert!(installed(&d, "v2.1.03 beta").is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn unpacking_writes_the_kit_and_clears_old_files_only() {
        let d = std::env::temp_dir().join(format!("dp-unpack-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for f in ["mine.txt", "stale.txt"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        std::fs::write(d.join("files.txt"), "stale.txt\r\n..\\mine.txt\r\nC:\\mine.txt").unwrap();
        unpack(&d).unwrap();
        assert!(d.join("compose.yml").exists() && d.join(r"box\install.sh").exists() && d.join(r"source\SHA256SUMS").exists() && loader(&d).exists());
        assert!(d.join("mine.txt").exists() && !d.join("stale.txt").exists());
        assert!(!std::fs::read(d.join(r"box\install.sh")).unwrap().contains(&b'\r'));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
