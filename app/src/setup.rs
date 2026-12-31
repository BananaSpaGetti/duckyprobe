// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

use crate::kit::Kit;
use crate::update::{FILE, MINE, number, swap};
use std::collections::BTreeSet;
use std::io::{Cursor, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW};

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
    let there = listed(dir);
    if std::fs::read_to_string(&mark).is_ok_and(|t| t.trim() == MINE) && !there.is_empty() && there.iter().all(|f| dir.join(f).exists()) {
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
    for gone in there.difference(&names) {
        let _ = std::fs::remove_file(dir.join(gone));
    }
    std::fs::write(dir.join("files.txt"), names.into_iter().collect::<Vec<_>>().join("\r\n")).map_err(|e| e.to_string())?;
    std::fs::write(&mark, MINE).map_err(|e| e.to_string())?;
    show_version(dir, UNINSTALL);
    Ok(())
}

fn entry(key: &str, name: &str) -> Option<String> {
    let (mut text, mut bytes) = ([0u16; 1024], 2048u32);
    let read = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut bytes) };
    (read == 0).then(|| String::from_utf16_lossy(&text[..(bytes as usize / 2).saturating_sub(1)]))
}

fn show_version(dir: &Path, key: &str) {
    if entry(key, "InstallLocation").is_some_and(|d| Path::new(&d) == dir) {
        let data = wide(MINE.trim_start_matches('v'));
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide("DisplayVersion").as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) };
    }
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

fn take_down(kit: &Kit, data_too: bool) -> Result<(), String> {
    if kit.dir.join("compose.yml").exists() && crate::kit::docker_exe().is_some() {
        let r = if data_too { kit.compose(&["down", "-v", "--rmi", "all"]) } else { kit.compose(&["down"]) };
        if !r.ok {
            return Err(if kit.docker(&["info"]).ok { crate::kit::tail(&r.text) } else { "Docker Desktop must be running to remove DuckyProbe. Open it, then try again.".into() });
        }
    }
    Ok(())
}

pub fn remove(kit: &Kit, data_too: bool) -> Result<(), String> {
    take_down(kit, data_too)?;
    for l in [start_menu(), desktop()].into_iter().flatten() {
        let _ = std::fs::remove_file(l);
    }
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(UNINSTALL).as_ptr()) };
    clear(&kit.dir);
    Ok(())
}

fn clear(dir: &Path) {
    let own = ["files.txt", "version.txt", "settings.json", "install.log", "port.txt", ".env", "DuckyProbe.old", "DuckyProbe.new"];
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

    use crate::fake;

    #[test]
    fn an_update_shows_its_number_in_the_list_of_windows() {
        let key = format!(r"Software\DuckyProbeTest{}", std::process::id());
        let set = |k: &str, v: &str| {
            let data = wide(v);
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, wide(&key).as_ptr(), wide(k).as_ptr(), REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32) };
        };
        let here = Path::new(r"C:\ที่ ลง\DuckyProbe");
        show_version(here, &key);
        assert_eq!(entry(&key, "DisplayVersion"), None);
        set("DisplayVersion", "1");
        set("InstallLocation", here.to_str().unwrap());
        show_version(Path::new(r"C:\other"), &key);
        let before = entry(&key, "DisplayVersion");
        show_version(here, &key);
        let after = entry(&key, "DisplayVersion");
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(&key).as_ptr()) };
        assert_eq!((before.as_deref(), after.as_deref()), (Some("1"), Some(MINE.trim_start_matches('v'))));
    }

    #[test]
    fn a_damaged_kit_is_repaired_at_the_same_version() {
        let d = fake::folder("repair");
        unpack(&d).unwrap();
        for gone in ["compose.yml", r"box\install.sh", r"source\duckyprobe-src.zip", "WebView2Loader.dll"] {
            std::fs::remove_file(d.join(gone)).unwrap();
            unpack(&d).unwrap();
            assert!(d.join(gone).exists(), "{gone}");
        }
        std::fs::write(d.join("LICENSE"), "same").unwrap();
        unpack(&d).unwrap();
        assert_eq!(std::fs::read(d.join("LICENSE")).unwrap(), b"same");
    }

    #[test]
    fn an_update_keeps_what_belongs_to_the_person_and_goes_on_after_a_stop() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = fake::folder("update");
        unpack(&d).unwrap();
        let mine = [(".env", "LAB_NET=10.79.31\n"), ("settings.json", "{\"auto_update\":false}"), ("port.txt", "8795"), ("DuckyProbe.old", "old")];
        for (f, t) in mine {
            std::fs::write(d.join(f), t).unwrap();
        }
        std::fs::write(d.join("version.txt"), "v2.1.03 beta").unwrap();
        for f in ["compose.yml", r"source\SHA256SUMS"] {
            std::fs::write(d.join(f), "of the old version").unwrap();
        }
        let hold = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.join(r"source\SHA256SUMS")).unwrap();
        std::fs::write(d.join("version.txt"), "v2.1.02 beta").unwrap();
        let e = unpack(&d).unwrap_err();
        assert!(e.contains("SHA256SUMS"), "{e}");
        assert_eq!(std::fs::read_to_string(d.join("version.txt")).unwrap(), "v2.1.02 beta");
        drop(hold);
        unpack(&d).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("version.txt")).unwrap(), MINE);
        assert!(std::fs::read_to_string(d.join("compose.yml")).unwrap().contains("services:"));
        for (f, t) in mine {
            assert_eq!(std::fs::read_to_string(d.join(f)).unwrap(), t, "{f}");
        }
    }

    #[test]
    fn the_packed_kit_is_whole() {
        use sha2::Digest;
        let d = fake::folder("whole");
        unpack(&d).unwrap();
        for f in listed(&d).iter().filter(|f| f.starts_with("box") || f.ends_with("SHA256SUMS")) {
            assert!(!std::fs::read(d.join(f)).unwrap().contains(&b'\r'), "{f}");
        }
        let sha = crate::update::hex(&sha2::Sha256::digest(std::fs::read(d.join(r"source\duckyprobe-src.zip")).unwrap()));
        assert_eq!(std::fs::read_to_string(d.join(r"source\SHA256SUMS")).unwrap().split_whitespace().next(), Some(sha.as_str()));
        let images = std::fs::read_to_string(d.join(r"box\images.txt")).unwrap();
        assert_eq!(images.lines().filter(|l| l.split_once("@sha256:").is_some_and(|(_, h)| h.len() == 64)).count(), 4);
    }

    #[test]
    fn removing_takes_our_files_only() {
        let d = fake::folder("remove");
        unpack(&d).unwrap();
        std::fs::create_dir_all(d.join(r"web\EBWebView\Default")).unwrap();
        for f in ["photo.jpg", r"box\note.txt", "settings.json", "install.log", "port.txt", ".env", "DuckyProbe.old", "DuckyProbe.new", r"web\EBWebView\Default\x"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        clear(&d);
        let mut left: Vec<_> = std::fs::read_dir(&*d).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["box", "photo.jpg"]);
        assert!(d.join(r"box\note.txt").exists() && !d.join(r"box\install.sh").exists());
        clear(&d);
        std::fs::create_dir_all(d.join("web")).unwrap();
        std::fs::write(d.join(r"web\site.html"), "x").unwrap();
        clear(&d);
        assert!(d.join(r"web\site.html").exists());
    }

    #[test]
    fn removing_from_docker_keeps_the_data_unless_asked() {
        let r = fake::docker("down", "");
        assert_eq!(take_down(&r.kit, false), Ok(()));
        assert_eq!((r.asked(" down"), r.asked("down -v --rmi all")), (1, 0));
        assert_eq!(take_down(&r.kit, true), Ok(()));
        assert_eq!(r.asked("down -v --rmi all"), 1);
        r.rules("down|1||cannot connect\ninfo|1||off");
        assert!(take_down(&r.kit, true).unwrap_err().contains("Docker Desktop must be running"));
        r.rules("down|1||volume is in use");
        assert_eq!(take_down(&r.kit, true), Err("volume is in use".into()));
        std::fs::remove_file(r.dir.join("compose.yml")).unwrap();
        assert_eq!(take_down(&r.kit, true), Ok(()));
    }

    #[test]
    fn only_paths_inside_the_folder_are_listed() {
        let d = fake::folder("list");
        assert!(listed(&d).is_empty());
        std::fs::write(d.join("files.txt"), "a.txt\r\nbox\\b.sh\r\n\r\n  \n..\\up\n\\root\n/root\nC:\\x\nbox\\..\\..\\x\n").unwrap();
        assert_eq!(listed(&d).into_iter().collect::<Vec<_>>(), ["a.txt", r"box\b.sh"]);
    }

    #[test]
    fn free_space_is_that_of_the_nearest_folder_that_exists() {
        let d = fake::folder("space");
        let here = free_gb(&d);
        assert!(here > 0 && free_gb(&d.join(r"not\there\yet")).abs_diff(here) <= 1);
        assert!(usual_dir().ends_with(r"Programs\DuckyProbe") && usual_dir().is_absolute());
    }

    #[test]
    fn a_shortcut_is_written_for_a_thai_folder() {
        let d = fake::folder("link");
        let exe = d.join(FILE);
        std::fs::write(&exe, "x").unwrap();
        link(Some(d.join("a.lnk")), &exe);
        link(None, &exe);
        assert!(std::fs::metadata(d.join("a.lnk")).unwrap().len() > 100);
        let out = std::process::Command::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe").args(["-NoProfile", "-Command", "[Console]::OutputEncoding = [Text.Encoding]::UTF8; $l = (New-Object -ComObject WScript.Shell).CreateShortcut($env:DP_LNK); $l.TargetPath; $l.WorkingDirectory"]).env("DP_LNK", d.join("a.lnk")).output().unwrap();
        let long = |t: &str| std::fs::canonicalize(t).ok();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let mut lines = text.lines();
        assert_eq!(long(lines.next().unwrap()), long(exe.to_str().unwrap()), "{text}");
        assert_eq!(long(lines.next().unwrap()), long(d.to_str().unwrap()), "{text}");
    }

    #[test]
    fn the_web_view_part_loads_from_a_thai_folder() {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join(r"target\ตัวโหลด web view");
        std::fs::create_dir_all(&d).unwrap();
        let _ = std::fs::remove_file(loader(&d));
        assert!(!load_web_view(&d));
        std::fs::write(loader(&d), LOADER).unwrap();
        assert!(load_web_view(&d));
    }

    #[test]
    fn the_program_file_goes_after_the_window_closes() {
        let d = fake::folder("self");
        std::fs::write(d.join(FILE), "x").unwrap();
        remove_self(&d);
        for _ in 0..40 {
            if !d.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        panic!("still there");
    }
}
