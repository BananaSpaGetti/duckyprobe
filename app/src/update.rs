// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

use crate::meter::{Speed, size};
use crate::net;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::Path;

const RELEASES: &str = match option_env!("DP_TEST_RELEASES") {
    Some(test) => test,
    None => "https://api.github.com/repos/BananaSpaGetti/duckyprobe/releases?per_page=20",
};
const FROM: &str = match option_env!("DP_TEST_FROM") {
    Some(test) => test,
    None => "https://github.com/BananaSpaGetti/duckyprobe/releases/download/",
};
pub const FILE: &str = "DuckyProbe.exe";
pub const MINE: &str = env!("DP_VERSION");

#[derive(Clone, Debug, PartialEq)]
pub struct New {
    pub tag: String,
    url: String,
    sha: String,
    size: u64,
}

#[cfg(test)]
impl New {
    pub fn of(tag: &str, file: &Value) -> New {
        New { tag: tag.into(), url: file["browser_download_url"].as_str().unwrap().into(), sha: file["digest"].as_str().unwrap()[7..].into(), size: file["size"].as_u64().unwrap() }
    }
}

pub fn number(text: &str) -> Option<[u32; 3]> {
    let text = text.trim().strip_prefix('v')?;
    let text = text.strip_suffix(" beta").unwrap_or(text);
    let parts: Vec<u32> = text.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    parts.try_into().ok()
}

fn pick(list: &Value, mine: &str) -> Option<New> {
    let now = number(mine)?;
    let mut best: Option<([u32; 3], New)> = None;
    for r in list.as_array()? {
        let tag = r["tag_name"].as_str().unwrap_or("");
        let Some(v) = number(tag) else { continue };
        let hidden = r["draft"] == true || (r["prerelease"] == true && !mine.contains("beta"));
        if hidden || v <= now || best.as_ref().is_some_and(|(b, _)| v <= *b) {
            continue;
        }
        let Some(file) = r["assets"].as_array().and_then(|a| a.iter().find(|f| f["name"] == FILE)) else { continue };
        let sha = file["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("");
        let url = file["browser_download_url"].as_str().unwrap_or("");
        if sha.len() != 64 || !url.starts_with(FROM) {
            continue;
        }
        best = Some((v, New { tag: tag.into(), url: url.into(), sha: sha.to_lowercase(), size: file["size"].as_u64().unwrap_or(0) }));
    }
    best.map(|(_, n)| n)
}

pub fn find() -> Result<Option<New>, String> {
    let a = net::call("GET", RELEASES, &[("Accept", "application/vnd.github+json".into())], None, 10)?;
    if a.ok() { Ok(pick(&a.json(), MINE)) } else { Err(format!("GitHub answered with code {}.", a.code)) }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn fetch(new: &New, dir: &Path, say: &dyn Fn(&str, Option<f32>)) -> Result<(), String> {
    let (full, start, speed) = (new.size.max(1), std::time::Instant::now(), std::cell::RefCell::new(Speed::default()));
    let all = net::download(&new.url, 200 << 20, &|n| {
        let mut s = speed.borrow_mut();
        s.mark(start.elapsed().as_secs_f64(), n);
        say(&format!("Downloading {}, {} / {}{}", new.tag, size(n), size(full), s.text()), Some((n as f32 / full as f32).min(1.0)));
    })?;
    if hex(&Sha256::digest(&all)) != new.sha {
        return Err("The downloaded file is not the one that was published. Nothing was changed.".into());
    }
    swap(&all, dir)
}

static SWAPPING: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn exit() -> ! {
    let _busy = SWAPPING.lock();
    std::process::exit(0)
}

pub fn swap(new: &[u8], dir: &Path) -> Result<(), String> {
    let (exe, part, old) = (dir.join(FILE), dir.join("DuckyProbe.new"), dir.join("DuckyProbe.old"));
    let _busy = SWAPPING.lock();
    std::fs::write(&part, new).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&old);
    if exe.exists() {
        std::fs::rename(&exe, &old).map_err(|e| e.to_string())?;
    }
    if let Err(e) = std::fs::rename(&part, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("The update could not be written, so the old version was put back. {e}"));
    }
    Ok(())
}

pub fn put_back(dir: &Path) -> bool {
    let _busy = SWAPPING.lock();
    std::fs::rename(dir.join("DuckyProbe.old"), dir.join(FILE)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rel(tag: &str, pre: bool, sha: &str, url: &str) -> Value {
        json!({ "tag_name": tag, "draft": false, "prerelease": pre, "assets": [{ "name": FILE, "digest": format!("sha256:{sha}"), "browser_download_url": url, "size": 9 }] })
    }

    #[test]
    fn picks_the_right_release() {
        let (sha, url) = ("a".repeat(64), format!("{FROM}x/{FILE}"));
        let list = json!([rel("v2.1.9", true, &sha, &url), rel("v2.1.10", true, &sha, &url), rel("v2.0.00", false, &sha, &url)]);
        assert_eq!(pick(&list, "v2.1.02 beta").unwrap().tag, "v2.1.10");
        assert!(pick(&list, "v2.1.02").is_none());
        assert!(pick(&list, "v2.1.10 beta").is_none());
        assert_eq!(pick(&list, "v1.0.00").unwrap().tag, "v2.0.00");
        for bad in [rel("v3.0.00", false, "", &url), rel("v3.0.00", false, &sha, "https://evil.example/a.exe"), rel("test", false, &sha, &url)] {
            assert!(pick(&json!([bad]), "v2.1.02 beta").is_none());
        }
        assert!(pick(&json!([{ "tag_name": "v3.0.00", "assets": [{ "name": "duckyprobe.zip" }] }]), "v2.1.02 beta").is_none());
    }

    #[test]
    fn swapping_keeps_the_old_file_aside() {
        let d = std::env::temp_dir().join(format!("dp-swap-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(FILE), "one").unwrap();
        swap(b"two", &d).unwrap();
        assert_eq!(std::fs::read(d.join(FILE)).unwrap(), b"two");
        assert_eq!(std::fs::read(d.join("DuckyProbe.old")).unwrap(), b"one");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_published_list_offers_the_next_release_to_the_beta() {
        let mut list: Value = serde_json::from_str(include_str!("../tests/releases.json")).unwrap();
        for mine in ["v2.1.03 beta", "v2.1.03"] {
            assert_eq!(pick(&list, mine), None);
        }
        assert_eq!(pick(&list, "v2.1.02 beta").unwrap().tag, "v2.1.03");
        for (tag, beta, offered) in [("v2.1.04", true, true), ("v2.1.04", false, true), ("v2.2.00", false, true), ("v3.0.00 beta", true, true), ("v2.1.03", false, false), ("v2.1.3", true, false), ("2.1.04", true, false), ("v2.1.04-beta", true, false), ("v2.2", true, false), ("V2.1.04", true, false), ("v2.1.04.1", true, false), ("v2.1.99999999999", true, false), ("", true, false)] {
            let mut next = list[0].clone();
            (next["tag_name"], next["prerelease"]) = (json!(tag), json!(beta));
            next["assets"][0]["browser_download_url"] = json!(format!("{FROM}{tag}/{FILE}"));
            let mut all = list.clone();
            all.as_array_mut().unwrap().insert(0, next);
            assert_eq!(pick(&all, "v2.1.03 beta").map(|n| n.tag), offered.then(|| tag.to_string()), "{tag} {beta}");
        }
        list[0]["tag_name"] = json!("v2.1.04");
        for (key, value) in [("draft", json!(true)), ("assets", json!([])), ("assets", Value::Null)] {
            let mut bad = list.clone();
            bad[0][key] = value;
            assert_eq!(pick(&bad, "v2.1.03 beta"), None, "{key}");
        }
        for (key, value) in [("digest", Value::Null), ("digest", json!("sha256:12")), ("name", json!("duckyprobe.exe")), ("browser_download_url", Value::Null)] {
            let mut bad = list.clone();
            bad[0]["assets"][0][key] = value;
            assert_eq!(pick(&bad, "v2.1.03 beta"), None, "{key}");
        }
        for odd in [json!({ "message": "API rate limit exceeded" }), Value::Null, json!([]), json!([1, "x", null])] {
            assert_eq!(pick(&odd, "v2.1.03 beta"), None);
        }
        assert_eq!(pick(&list, "damaged"), None);
    }

    fn new(port: u16, path: &str, data: &[u8]) -> New {
        New { tag: "v2.1.04".into(), url: format!("http://127.0.0.1:{port}/{path}"), sha: hex(&Sha256::digest(data)), size: data.len() as u64 }
    }

    #[test]
    fn a_download_replaces_the_program_only_when_it_is_whole_and_right() {
        let data: Vec<u8> = (0..300_000u32).flat_map(|n| n.to_le_bytes()).collect();
        let whole = data.clone();
        let w = crate::fake::web(move |head, _| match head.split(' ').nth(1).unwrap() {
            "/moved" => b"HTTP/1.1 302 X\r\nLocation: /good\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec(),
            "/good" => crate::fake::page(200, &whole),
            "/cut" => crate::fake::page(200, &whole)[..500_000].to_vec(),
            "/open" => [b"HTTP/1.1 200 X\r\nConnection: close\r\n\r\n".as_slice(), &whole[..500_000]].concat(),
            _ => crate::fake::page(404, b"no"),
        });
        let d = crate::fake::folder("fetch");
        let state = || (std::fs::read(d.join(FILE)).unwrap(), std::fs::read(d.join("DuckyProbe.old")).ok());
        std::fs::write(d.join(FILE), "one").unwrap();
        for (path, sha_of, words) in [("cut", &data[..], ""), ("open", &data, "not the one that was published"), ("good", b"other", "not the one that was published"), ("gone", &data, "code 404")] {
            let e = fetch(&new(w.port, path, sha_of), &d, &|_, _| {}).unwrap_err();
            assert!(e.contains(words) && !e.is_empty(), "{path}: {e}");
            assert_eq!(state(), (b"one".to_vec(), None), "{path}");
            assert!(!d.join("DuckyProbe.new").exists(), "{path}");
        }
        for path in ["good", "moved"] {
            std::fs::write(d.join(FILE), "one").unwrap();
            let said = std::cell::RefCell::new(Vec::new());
            fetch(&new(w.port, path, &data), &d, &|t, p| said.borrow_mut().push((t.to_string(), p))).unwrap();
            assert_eq!(state(), (data.clone(), Some(b"one".to_vec())), "{path}");
            assert_eq!(said.borrow().last().unwrap(), &("Downloading v2.1.04, 1 MB / 1 MB".to_string(), Some(1.0)));
        }
        assert!(fetch(&new(1, "x", &data), &d, &|_, _| {}).is_err());
        assert_eq!(state().0, data);
    }

    #[test]
    fn a_program_that_runs_can_be_replaced_and_is_never_lost() {
        let d = crate::fake::folder("running");
        std::fs::copy(r"C:\Windows\System32\PING.EXE", d.join(FILE)).unwrap();
        let real = std::fs::read(d.join(FILE)).unwrap();
        let mut runs = std::process::Command::new(d.join(FILE)).args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        swap(b"two", &d).unwrap();
        assert_eq!((std::fs::read(d.join(FILE)).unwrap(), std::fs::read(d.join("DuckyProbe.old")).unwrap()), (b"two".to_vec(), real));
        assert!(swap(b"three", &d).is_err());
        assert_eq!(std::fs::read(d.join(FILE)).unwrap(), b"two");
        runs.kill().unwrap();
        runs.wait().unwrap();
        swap(b"three", &d).unwrap();
        assert_eq!((std::fs::read(d.join(FILE)).unwrap(), std::fs::read(d.join("DuckyProbe.old")).unwrap()), (b"three".to_vec(), b"two".to_vec()));
    }

    #[test]
    fn a_program_that_is_locked_stays() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = crate::fake::folder("locked");
        std::fs::write(d.join(FILE), "one").unwrap();
        let hold = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.join(FILE)).unwrap();
        assert!(swap(b"two", &d).is_err());
        drop(hold);
        assert_eq!(std::fs::read(d.join(FILE)).unwrap(), b"one");
        swap(b"two", &d).unwrap();
        assert_eq!(std::fs::read(d.join(FILE)).unwrap(), b"two");
        assert!(swap(b"x", &d.join("not there")).is_err());
    }

    #[test]
    fn two_updates_at_once_leave_one_whole_program() {
        let d = crate::fake::folder("both");
        std::fs::write(d.join(FILE), "one").unwrap();
        let (a, b) = (vec![b'a'; 3_000_000], vec![b'b'; 3_000_000]);
        std::thread::scope(|s| {
            s.spawn(|| swap(&a, &d).unwrap());
            s.spawn(|| swap(&b, &d).unwrap());
        });
        let (now, old) = (std::fs::read(d.join(FILE)).unwrap(), std::fs::read(d.join("DuckyProbe.old")).unwrap());
        assert!((now == a && old == b) || (now == b && old == a));
    }
}
