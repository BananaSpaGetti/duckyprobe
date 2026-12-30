use crate::meter::{Sizes, Speed, size};
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const NO_WINDOW: u32 = 0x0800_0000;
const USUAL: u64 = 2_900_000_000;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub auto_update: bool,
    pub background: bool,
    pub told: bool,
    pub dark: bool,
    pub port: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { auto_update: true, background: true, told: false, dark: false, port: 8790 }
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

const NETS: [&str; 7] = ["172.31.79", "172.29.79", "172.27.79", "10.79.31", "10.179.31", "192.168.179", "192.168.231"];

fn net_in(text: &str) -> &str {
    text.lines().find_map(|l| l.trim().strip_prefix("LAB_NET=")).filter(|n| !n.is_empty()).unwrap_or(NETS[0])
}

fn with_net(text: &str, net: &str) -> String {
    text.lines().filter(|l| !l.trim().starts_with("LAB_NET=")).map(|l| format!("{l}\n")).collect::<String>() + &format!("LAB_NET={net}\n")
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

    fn env_text(&self) -> String {
        std::fs::read_to_string(self.dir.join(".env")).unwrap_or_default()
    }

    pub fn practice(&self) -> String {
        format!("http://{}.10:8080/", net_in(&self.env_text()))
    }

    fn up(&self) -> Result<(), String> {
        let mut up = self.compose(&["up", "-d"]);
        for net in NETS {
            if up.ok || !up.text.contains("Pool overlaps") {
                break;
            }
            std::fs::write(self.dir.join(".env"), with_net(&self.env_text(), net)).map_err(|e| e.to_string())?;
            up = self.compose(&["up", "-d"]);
        }
        match up.ok {
            true => Ok(()),
            false if up.text.contains("Pool overlaps") => Err("Other Docker projects use every network address DuckyProbe can take. Remove Docker networks you no longer need, then try again.".into()),
            false => Err(tail(&up.text)),
        }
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
        r.ok && r.text.trim() != "0"
    }

    pub fn stop(&self) -> Result<(), String> {
        let r = self.compose(&["stop", "-t", "40"]);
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
        self.up()?;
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

    fn wanted(&self) -> Sizes {
        let list = std::fs::read_to_string(self.dir.join("box/images.txt")).unwrap_or_default();
        let new = |l: &&str| l.split_once(' ').is_some_and(|(name, from)| from.contains("@sha256:") && !self.engine(&["docker", "image", "inspect", "-f", "{{.Id}}", name]).text.contains(from.split('@').nth(1).unwrap_or(from)));
        Sizes::look_up(&list.lines().filter(new).filter_map(|l| l.split_once(' ').map(|p| p.1.trim())).collect::<Vec<_>>())
    }

    fn install(&self, say: &dyn Fn(&str, Option<f32>)) -> Result<(), String> {
        let exe = docker_exe().ok_or("Docker Desktop is not installed.")?;
        say("Preparing the download", None);
        let mut seen = Progress { sizes: self.wanted(), ..Progress::default() };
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
        let (base, start) = (self.received(), Instant::now());
        let mut last = start;
        loop {
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(line) => {
                    let _ = writeln!(log, "{line}");
                    seen.read(&line);
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if last.elapsed() >= Duration::from_secs(1)
                && let (Some(a), Some(b)) = (base, self.received())
            {
                last = Instant::now();
                seen.count(start.elapsed().as_secs_f64(), b.saturating_sub(a));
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
    speed: Speed,
    sizes: Sizes,
    layers: std::collections::HashMap<String, bool>,
}

impl Progress {
    pub fn count(&mut self, at: f64, bytes: u64) {
        self.bytes = bytes;
        self.speed.mark(at, bytes);
    }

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
        if what == "Already exists" {
            self.sizes.have(id);
        }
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
        let total = match self.sizes.total() {
            0 if !self.update => USUAL,
            n => n,
        };
        let (what, speed) = (if self.update { "Downloading the new version" } else { "Downloading" }, self.speed.text());
        if total == 0 {
            return (format!("{what}, {} so far{speed}", size(self.bytes)), None);
        }
        let part = (self.bytes as f64 / total as f64).min(0.99) as f32;
        (format!("{what}, {} / {}{speed}", size(self.bytes.min(total)), size(total)), Some(part))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_network_number_keeps_the_other_lines() {
        assert_eq!(net_in(""), "172.31.79");
        assert_eq!(net_in("LAB_NET=\n"), "172.31.79");
        let first = with_net("KIT_NAME=x", "172.29.79");
        assert_eq!(first, "KIT_NAME=x\nLAB_NET=172.29.79\n");
        let second = with_net(&first, "10.79.31");
        assert_eq!((second.as_str(), net_in(&second)), ("KIT_NAME=x\nLAB_NET=10.79.31\n", "10.79.31"));
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let file = ["../kit/compose.yml", "../compose.yml"].iter().find_map(|f| std::fs::read_to_string(here.join(f)).ok()).unwrap();
        assert!(file.contains(&format!("${{LAB_NET:-{}}}.10", NETS[0])));
    }

    #[test]
    fn progress_goes_from_start_to_end() {
        let mut p = Progress::default();
        p.read("#0 [downloading part 1 of 4]");
        p.read("aaaaaaaaaaaa: Pulling fs layer");
        p.read("bbbbbbbbbbbb: Pulling fs layer");
        p.read("aaaaaaaaaaaa: Verifying Checksum");
        p.read("aaaaaaaaaaaa: Download complete");
        p.count(0.0, 1_442_000_000);
        p.count(1.0, 1_450_000_000);
        assert_eq!(p.now(), ("Downloading, 1.45 GB / 2.90 GB · 8.0 MB/s".into(), Some(0.5)));
        p.read("bbbbbbbbbbbb: Download complete");
        assert_eq!(p.now(), ("Unpacking. This takes a few minutes".into(), None));
        p.read("#0 [downloading part 2 of 4]");
        p.bytes = 9_000_000_000;
        assert_eq!(p.now(), ("Downloading, 2.90 GB / 2.90 GB · 8.0 MB/s".into(), Some(0.99)));
        p.read("#0 [connection problem, trying again]");
        assert_eq!(p.now(), ("Connection problem, trying again".into(), None));
        p.read("cccccccccccc: Pulling fs layer");
        assert_eq!(p.now().1, Some(0.99));
    }

    #[test]
    fn an_update_counts_only_what_is_missing() {
        let mut p = Progress { sizes: Sizes::of(&[("aaaaaaaaaaaa", 300_000_000), ("bbbbbbbbbbbb", 200_000_000)]), ..Progress::default() };
        p.read("#0 [saving your data before the update]");
        assert_eq!(p.now(), ("Saving your data before the update".into(), None));
        p.read("#0 [downloading part 1 of 4]");
        p.read("aaaaaaaaaaaa: Already exists");
        p.read("bbbbbbbbbbbb: Pulling fs layer");
        p.bytes = 100_000_000;
        assert_eq!(p.now(), ("Downloading the new version, 100 MB / 200 MB".into(), Some(0.5)));
        p.sizes = Sizes::default();
        assert_eq!(p.now(), ("Downloading the new version, 100 MB so far".into(), None));
    }
}
