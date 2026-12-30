use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const NO_WINDOW: u32 = 0x0800_0000;
const SIZE_GB: f32 = 2.9;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub auto_update: bool,
    pub stop_on_close: bool,
    pub port: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { auto_update: true, stop_on_close: false, port: 8790 }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Settings {
        std::fs::read(dir.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(text) = serde_json::to_vec_pretty(self) {
            let part = dir.join("settings.json.part");
            if std::fs::write(&part, text).is_ok() {
                let _ = std::fs::rename(&part, dir.join("settings.json"));
            }
        }
    }
}

pub struct Out {
    pub ok: bool,
    pub text: String,
}

#[derive(Clone)]
pub struct Kit {
    pub dir: PathBuf,
    pub port: u16,
}

pub fn docker_exe() -> Option<PathBuf> {
    let base = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| r"C:\Program Files".into());
    let usual = base.join(r"Docker\Docker\resources\bin\docker.exe");
    if usual.exists() {
        return Some(usual);
    }
    std::env::split_paths(&std::env::var_os("PATH")?).map(|p| p.join("docker.exe")).find(|p| p.exists())
}

fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    if let Some(bin) = exe.parent() {
        let mut paths = vec![bin.to_path_buf()];
        paths.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
        if let Ok(p) = std::env::join_paths(paths) {
            c.env("PATH", p);
        }
    }
    c.stdin(Stdio::null()).creation_flags(NO_WINDOW);
    c
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(4)..].join("\n")
}

impl Kit {
    pub fn docker<S: AsRef<OsStr>>(&self, args: &[S]) -> Out {
        let Some(exe) = docker_exe() else { return Out { ok: false, text: "Docker Desktop is not installed.".into() } };
        match command(&exe).args(args).env("PANEL_PORT", self.port.to_string()).output() {
            Ok(o) => Out { ok: o.status.success(), text: format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)) },
            Err(e) => Out { ok: false, text: e.to_string() },
        }
    }

    fn with_compose(&self, args: &[&str]) -> Vec<String> {
        let file = self.dir.join("compose.yml").to_string_lossy().into_owned();
        ["compose".to_string(), "-f".into(), file].into_iter().chain(args.iter().map(|a| a.to_string())).collect()
    }

    pub fn compose(&self, args: &[&str]) -> Out {
        self.docker(&self.with_compose(args))
    }

    pub fn practice(&self) -> Result<String, String> {
        let text = std::fs::read_to_string(self.dir.join("compose.yml")).map_err(|e| e.to_string())?;
        let host = text.lines().find_map(|l| l.trim().strip_prefix("SHOP_V4:")).map(|h| h.trim().trim_matches(['"', '\''])).ok_or("There is no practice shop.")?;
        Ok(format!("http://{host}:8080/"))
    }

    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn engine(&self, args: &[&str]) -> Out {
        let mut all = vec!["exec", "-T", "engine"];
        all.extend(args);
        self.compose(&all)
    }

    pub fn running(&self) -> bool {
        let r = self.compose(&["ps", "-q", "--status", "running", "engine"]);
        r.ok && !r.text.trim().is_empty()
    }

    fn reachable(&self) -> bool {
        let r = self.compose(&["port", "engine", "8787"]);
        r.ok && r.text.lines().any(|l| l.trim().ends_with(&format!(":{}", self.port)))
    }

    pub fn testing(&self) -> bool {
        const ASK: &str = r#"cd /opt/artex && docker compose exec -T postgres sh -c 'psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Atc "select count(*) from tasks where deleted_at is null and not paused and status in ('"'"'created'"'"','"'"'running'"'"')"'"#;
        let r = self.engine(&["sh", "-c", ASK]);
        !r.ok || r.text.trim() != "0"
    }

    pub fn stop(&self) -> Result<(), String> {
        let r = self.compose(&["stop"]);
        if r.ok { Ok(()) } else { Err(tail(&r.text)) }
    }

    fn start_docker(&self, say: &dyn Fn(&str, Option<f32>)) -> Result<(), String> {
        if docker_exe().is_none() {
            return Err("Docker Desktop is not installed.".into());
        }
        if self.docker(&["info"]).ok {
            return Ok(());
        }
        say("Starting Docker Desktop", None);
        let base = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| r"C:\Program Files".into());
        let app = base.join(r"Docker\Docker\Docker Desktop.exe");
        if !app.exists() {
            return Err("Open Docker Desktop yourself, then try again.".into());
        }
        Command::new(app).spawn().map_err(|e| e.to_string())?;
        for _ in 0..120 {
            std::thread::sleep(Duration::from_secs(2));
            if self.docker(&["info"]).ok {
                return Ok(());
            }
        }
        Err("Docker Desktop did not start within 4 minutes. Open it yourself and look at its window.".into())
    }

    pub fn start(&self, say: &dyn Fn(&str, Option<f32>)) -> Result<(), String> {
        self.start_docker(say)?;
        say("Starting DuckyProbe", None);
        if !self.running() && std::net::TcpListener::bind(("127.0.0.1", self.port)).is_err() {
            return Err(format!("Port {} is used by another program.", self.port));
        }
        let up = self.compose(&["up", "-d"]);
        if !up.ok {
            return Err(tail(&up.text));
        }
        if !self.reachable() {
            let up = self.compose(&["up", "-d", "--force-recreate"]);
            if !up.ok {
                return Err(tail(&up.text));
            }
        }
        if !(0..90).any(|_| self.engine(&["docker", "info"]).ok || { std::thread::sleep(Duration::from_secs(1)); false }) {
            return Err("The DuckyProbe box did not start.".into());
        }
        if self.engine(&["sh", "/box/ready.sh"]).ok {
            let up = self.engine(&["docker", "compose", "up", "-d", "--no-build"]);
            return if up.ok { Ok(()) } else { Err(tail(&up.text)) };
        }
        self.install(say)
    }

    fn received(&self) -> Option<u64> {
        let r = self.engine(&["cat", "/sys/class/net/eth0/statistics/rx_bytes"]);
        r.text.trim().parse().ok().filter(|_| r.ok)
    }

    fn install(&self, say: &dyn Fn(&str, Option<f32>)) -> Result<(), String> {
        let exe = docker_exe().ok_or("Docker Desktop is not installed.")?;
        let log_path = self.dir.join("install.log");
        let mut log = std::fs::File::create(&log_path).map_err(|e| e.to_string())?;
        let mut run = command(&exe)
            .args(self.with_compose(&["exec", "-T", "engine", "sh", "/box/install.sh"]))
            .env("PANEL_PORT", self.port.to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let (tx, rx) = mpsc::channel::<String>();
        let out = run.stdout.take().ok_or("no output")?;
        let err = run.stderr.take().ok_or("no output")?;
        let tx2 = tx.clone();
        let a = std::thread::spawn(move || BufReader::new(out).lines().map_while(Result::ok).for_each(|l| drop(tx.send(l))));
        let b = std::thread::spawn(move || BufReader::new(err).lines().map_while(Result::ok).for_each(|l| drop(tx2.send(l))));
        let mut seen = Progress::default();
        say("Preparing the download", None);
        let base = self.received();
        loop {
            match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(line) => {
                    let _ = writeln!(log, "{line}");
                    seen.read(&line);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let (Some(a), Some(b)) = (base, self.received()) {
                        seen.bytes = b.saturating_sub(a);
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            let (text, part) = seen.now();
            say(&text, part);
        }
        let _ = (a.join(), b.join());
        if run.wait().map_err(|e| e.to_string())?.success() {
            Ok(())
        } else {
            Err(format!("The installation stopped. What is already downloaded is kept, so you can try again. Details: {}", log_path.display()))
        }
    }
}

#[derive(Default)]
pub struct Progress {
    what: String,
    pulling: bool,
    update: bool,
    trouble: bool,
    bytes: u64,
    layers: std::collections::HashMap<String, bool>,
}

impl Progress {
    pub fn read(&mut self, line: &str) {
        if let Some(text) = line.strip_prefix('#').and_then(|l| l.split_once(" [")).and_then(|(_, t)| t.split(']').next()) {
            self.layers.clear();
            self.trouble = text.starts_with("connection problem");
            self.pulling = text.starts_with("downloading part") || self.trouble;
            self.update |= text.contains("update");
            let mut c = text.chars();
            self.what = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
            return;
        }
        let Some((id, what)) = line.split_once(": ") else { return };
        if !self.pulling || id.len() != 12 {
            return;
        }
        self.trouble = false;
        match what {
            "Pulling fs layer" | "Waiting" => self.layers.insert(id.into(), false),
            "Download complete" | "Pull complete" | "Already exists" => self.layers.insert(id.into(), true),
            _ => None,
        };
    }

    pub fn now(&self) -> (String, Option<f32>) {
        if !self.pulling || self.trouble {
            return (if self.what.is_empty() { "Preparing the download".into() } else { self.what.clone() }, None);
        }
        if !self.layers.is_empty() && self.layers.values().all(|d| *d) {
            return ("Unpacking. This takes a few minutes".into(), None);
        }
        let gb = self.bytes as f32 / 1e9;
        if self.update {
            return (format!("Downloading the new version, {gb:.1} GB so far"), None);
        }
        (format!("Downloading, {:.1} of {SIZE_GB} GB", gb.min(SIZE_GB)), Some((gb / SIZE_GB).min(0.99)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_goes_from_start_to_end() {
        let mut p = Progress::default();
        p.read("#0 [downloading part 1 of 4]");
        p.read("aaaaaaaaaaaa: Pulling fs layer");
        p.read("bbbbbbbbbbbb: Pulling fs layer");
        p.read("aaaaaaaaaaaa: Verifying Checksum");
        p.read("aaaaaaaaaaaa: Download complete");
        p.bytes = 1_450_000_000;
        assert_eq!(p.now(), ("Downloading, 1.5 of 2.9 GB".into(), Some(0.5)));
        p.read("bbbbbbbbbbbb: Download complete");
        assert_eq!(p.now(), ("Unpacking. This takes a few minutes".into(), None));
        p.read("#0 [downloading part 2 of 4]");
        p.bytes = 9_000_000_000;
        assert_eq!(p.now(), ("Downloading, 2.9 of 2.9 GB".into(), Some(0.99)));
        p.read("#0 [connection problem, trying again]");
        assert_eq!(p.now(), ("Connection problem, trying again".into(), None));
        p.read("cccccccccccc: Pulling fs layer");
        assert_eq!(p.now().1, Some(0.99));
    }

    #[test]
    fn an_update_shows_no_wrong_percentage() {
        let mut p = Progress::default();
        p.read("#0 [saving your data before the update]");
        assert_eq!(p.now(), ("Saving your data before the update".into(), None));
        p.read("#0 [downloading part 1 of 4]");
        p.bytes = 300_000_000;
        assert_eq!(p.now(), ("Downloading the new version, 0.3 GB so far".into(), None));
    }
}
