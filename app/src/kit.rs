// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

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
    pub said: String,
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

pub fn tail(text: &str) -> String {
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
        let Some(exe) = docker_exe() else { return Out { ok: false, said: String::new(), text: "Docker Desktop is not installed.".into() } };
        match command(&exe).args(args).env("PANEL_PORT", self.port.to_string()).output() {
            Ok(o) => {
                let said = String::from_utf8_lossy(&o.stdout).into_owned();
                Out { ok: o.status.success(), text: format!("{said}{}", String::from_utf8_lossy(&o.stderr)), said }
            }
            Err(e) => Out { ok: false, said: String::new(), text: e.to_string() },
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
        r.ok && !r.said.trim().is_empty()
    }

    fn reachable(&self) -> bool {
        let r = self.compose(&["port", "engine", "8787"]);
        r.ok && r.text.lines().any(|l| l.trim().ends_with(&format!(":{}", self.port)))
    }

    pub fn testing(&self) -> bool {
        const ASK: &str = r#"cd /opt/artex && docker compose exec -T postgres sh -c 'psql -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Atc "select count(*) from tasks where deleted_at is null and not paused and status in ('"'"'created'"'"','"'"'running'"'"')"'"#;
        let r = self.engine(&["sh", "-c", ASK]);
        r.ok && r.said.trim() != "0"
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
            return Err(format!("Port {} is used by another program. Close that program, or write another number, for example 8795, in a new file port.txt in {}. Then close this window and open DuckyProbe again.", self.port, self.dir.display()));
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
        r.said.trim().parse().ok().filter(|_| r.ok)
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
        let (mut last, mut full) = (start, false);
        loop {
            match rx.recv_timeout(Duration::from_secs(1)) {
                Ok(line) => {
                    let _ = writeln!(log, "{line}");
                    seen.read(&line);
                    full |= line.contains("no space left on device");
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
        } else if full {
            Err("The disk is full. DuckyProbe needs about 10 GB of free space. Make room, then try again.".into())
        } else if seen.trouble {
            Err("The download stopped. Check your internet connection. What is already downloaded is kept, so you can try again.".into())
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
        if let Some(text) = line.strip_prefix('#').and_then(|l| l.split_once(" [")).filter(|(n, _)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).and_then(|(_, t)| t.split(']').next()).filter(|t| !t.is_empty() && *t != "internal") {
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

    use crate::fake;
    use std::cell::RefCell;

    const WARN: &str = "WARNING: Error loading config file\\n";

    #[test]
    fn a_warning_of_docker_is_not_an_answer() {
        let r = fake::docker("warn", &format!("ps -q|0||{WARN}\npsql|0|0\\n|{WARN}\nrx_bytes|0|77\\n|{WARN}\nport engine|0||{WARN}"));
        assert!(!r.kit.running(), "running");
        assert!(!r.kit.testing(), "testing");
        assert_eq!(r.kit.received(), Some(77));
        assert!(!r.kit.reachable(), "reachable");
        r.rules(&format!("ps -q|0|abc\\n|{WARN}\npsql|0|2\\n|{WARN}\nport engine|0|127.0.0.1:{}\\n|{WARN}", r.kit.port));
        assert!(r.kit.running() && r.kit.testing() && r.kit.reachable());
        r.rules("ps -q|1|abc\npsql|1|2\nrx_bytes|1|5\nport engine|1|x");
        assert!(!r.kit.running() && !r.kit.testing() && !r.kit.reachable() && r.kit.received().is_none());
    }

    fn up_rules(port: u16, more: &str) -> String {
        format!("{more}\nport engine|0|127.0.0.1:{port}\\n")
    }

    fn started(r: &fake::Rig) -> (Result<(), String>, Vec<String>) {
        let said = RefCell::new(Vec::new());
        let end = r.kit.start(&|t, _| {
            if said.borrow().last().is_none_or(|l| l != t) {
                said.borrow_mut().push(t.to_string())
            }
        });
        (end, said.into_inner())
    }

    #[test]
    fn a_start_of_what_is_installed_only_starts_it() {
        let r = fake::docker("start", "");
        r.rules(&up_rules(r.kit.port, "exec -T engine docker info|1|||2"));
        assert_eq!(started(&r), (Ok(()), vec!["Starting DuckyProbe".to_string()]));
        assert_eq!((r.asked("compose up -d --no-build"), r.asked("install.sh"), r.asked("--force-recreate"), r.asked("engine docker info")), (1, 0, 0, 3));
        assert!(r.log().iter().filter(|l| l.starts_with("compose")).all(|l| l.contains(r.dir.join("compose.yml").to_str().unwrap())));
        r.rules(&up_rules(r.kit.port, "compose up -d --no-build|1|one\\ntwo\\n\\nthree\\nfour\\nfive\\n"));
        assert_eq!(started(&r).0, Err("two\nthree\nfour\nfive".into()));
    }

    #[test]
    fn a_box_without_its_address_is_made_again() {
        let r = fake::docker("lost", "port engine|0|");
        assert!(started(&r).0.is_ok());
        assert_eq!(r.asked("up -d --force-recreate"), 1);
        r.rules("port engine|0|\n--force-recreate|1||broken");
        assert_eq!(started(&r).0, Err("broken".into()));
    }

    #[test]
    fn a_port_in_use_is_said_with_the_way_out() {
        let hold = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let r = fake::docker_at("port", "", hold.local_addr().unwrap().port());
        let e = started(&r).0.unwrap_err();
        assert!(e.contains(&format!("Port {} is used by another program", r.kit.port)) && e.contains("port.txt") && e.contains(r.dir.to_str().unwrap()), "{e}");
        assert_eq!(r.asked("up -d"), 0);
        r.rules(&up_rules(r.kit.port, "ps -q|0|abc"));
        assert_eq!(started(&r).0, Ok(()));
    }

    #[test]
    fn a_taken_network_address_is_replaced_by_a_free_one() {
        let r = fake::docker("nets", "");
        std::fs::write(r.dir.join(".env"), "KIT_NAME=x\n").unwrap();
        r.rules(&up_rules(r.kit.port, "up -d|1||invalid pool request: Pool overlaps with other one|3"));
        assert_eq!(started(&r).0, Ok(()));
        assert_eq!(std::fs::read_to_string(r.dir.join(".env")).unwrap(), format!("KIT_NAME=x\nLAB_NET={}\n", NETS[2]));
        assert_eq!(r.kit.practice(), format!("http://{}.10:8080/", NETS[2]));
        r.rules("up -d|1||Pool overlaps with other one");
        assert!(started(&r).0.unwrap_err().contains("every network address"));
        r.rules("up -d|1||no such image");
        assert_eq!(started(&r).0, Err("no such image".into()));
    }

    #[test]
    fn a_first_start_installs_and_a_failed_one_says_why() {
        let r = fake::docker("install", "");
        let more = |end: &str| up_rules(r.kit.port, &format!("ready.sh|1\nrx_bytes|0|5\n{end}"));
        std::fs::create_dir_all(r.dir.join("box")).unwrap();
        std::fs::write(r.dir.join("box/images.txt"), "a:local nowhere\nb:local x/b@sha256:77\nodd\n").unwrap();
        r.rules(&more("image inspect|0|sha256:77\ninstall.sh|0|#0 [downloading part 1 of 4]\\naaaaaaaaaaaa: Pulling fs layer\\n|oops\\n"));
        let (end, said) = started(&r);
        assert_eq!(end, Ok(()));
        assert!(said.contains(&"Preparing the download".to_string()) && said.iter().any(|s| s.starts_with("Downloading")), "{said:?}");
        let log = std::fs::read_to_string(r.dir.join("install.log")).unwrap();
        assert!(log.contains("Pulling fs layer") && log.contains("oops"));
        r.rules(&more("install.sh|1|#0 [downloading part 1 of 4]\\n|boom\\n"));
        let e = started(&r).0.unwrap_err();
        assert!(e.contains("you can try again") && e.contains("install.log"), "{e}");
        r.rules(&more("install.sh|1|#0 [downloading part 1 of 4]\\n|failed to register layer: write /x: no space left on device\\n"));
        let e = started(&r).0.unwrap_err();
        assert!(e.contains("disk is full") && e.contains("10 GB"), "{e}");
        r.rules(&more("install.sh|1|#0 [connection problem, trying again]\\n"));
        let e = started(&r).0.unwrap_err();
        assert!(e.contains("internet connection") && e.contains("you can try again"), "{e}");
    }

    #[test]
    fn docker_that_is_off_is_started() {
        let r = fake::docker("off", "info|1||not running");
        assert_eq!(started(&r).0, Err("Open Docker Desktop yourself, then try again.".into()));
        let base = PathBuf::from(std::env::var_os("ProgramFiles").unwrap()).join(r"Docker\Docker");
        let app = base.join("Docker Desktop.exe");
        std::fs::copy(r"C:\Windows\System32\whoami.exe", &app).unwrap();
        r.rules(&up_rules(r.kit.port, "info|1||not running|2"));
        let (end, said) = started(&r);
        std::fs::remove_file(app).unwrap();
        assert_eq!((end, said[0].as_str()), (Ok(()), "Starting Docker Desktop"));
    }

    #[test]
    fn a_pc_without_docker_is_told_so() {
        let _env = fake::ENV.write().unwrap_or_else(|e| e.into_inner());
        let keep: Vec<_> = ["ProgramFiles", "PATH"].map(|k| (k, std::env::var_os(k))).into();
        let d = fake::folder("none");
        for (k, _) in &keep {
            unsafe { std::env::set_var(k, &*d) };
        }
        let kit = Kit { dir: d.to_path_buf(), port: 8790 };
        let got = (docker_exe(), kit.start(&|_, _| {}), kit.running(), kit.testing(), kit.stop());
        std::fs::write(d.join("docker.exe"), "not a program").unwrap();
        let (found, odd) = (docker_exe(), kit.compose(&["ps"]));
        for (k, v) in keep {
            unsafe { v.map_or_else(|| std::env::remove_var(k), |v| std::env::set_var(k, v)) };
        }
        let no = || Err("Docker Desktop is not installed.".to_string());
        assert_eq!(got, (None, no(), false, false, no()));
        assert_eq!((found, odd.ok), (Some(d.join("docker.exe")), false));
        assert!(!odd.text.is_empty());
    }

    #[test]
    fn stopping_says_what_went_wrong() {
        let r = fake::docker("stop", "");
        assert_eq!(r.kit.stop(), Ok(()));
        assert_eq!(r.asked("stop -t 40"), 1);
        r.rules("stop|1||daemon gone");
        assert_eq!(r.kit.stop(), Err("daemon gone".into()));
    }

    #[test]
    fn settings_survive_damage_and_keep_what_is_known() {
        let d = fake::folder("settings");
        let read = || Settings::load(&d);
        assert!(read().auto_update && read().background && !read().told && read().port == 8790);
        for bad in ["", "{", "[]", "null", "{\"port\":\"x\"}", "{\"port\":70000}"] {
            std::fs::write(d.join("settings.json"), bad).unwrap();
            assert!(read().auto_update && read().port == 8790, "{bad}");
        }
        std::fs::write(d.join("settings.json"), "{\"auto_update\":false,\"later\":1}").unwrap();
        assert!(!read().auto_update && read().background);
        let mine = Settings { dark: true, told: true, port: 9000, ..read() };
        mine.save(&d);
        assert!(!read().auto_update && read().dark && read().told && read().port == 9000);
        assert!(!d.join("settings.json.part").exists());
        mine.save(&d.join("not there"));
    }

    #[test]
    fn building_from_source_shows_its_steps_and_nothing_else() {
        let mut p = Progress::default();
        p.read("#0 [no ready-made program to download, building it from source: 15-40 minutes]");
        for l in ["#1 [internal] load build definition from Dockerfile", "#12 11.52 Get:1 http://deb.debian.org bookworm InRelease [151 kB]", "", "x: y", "#0 [", "#", "# [x]"] {
            p.read(l);
            assert_eq!(p.now(), ("No ready-made program to download, building it from source: 15-40 minutes".into(), None), "{l}");
        }
        p.read("#12 [worker 3/9] RUN apt-get update");
        assert_eq!(p.now(), ("Worker 3/9".into(), None));
        assert_eq!(Progress::default().now(), ("Preparing the download".into(), None));
    }
}
