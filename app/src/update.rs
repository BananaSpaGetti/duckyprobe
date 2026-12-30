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
}
