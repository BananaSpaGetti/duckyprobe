// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

use crate::kit::Kit;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, OnceLock, RwLock, RwLockReadGuard};

static COUNT: AtomicUsize = AtomicUsize::new(0);
pub static ENV: RwLock<()> = RwLock::new(());

pub struct Folder(pub PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for Folder {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

pub fn folder(name: &str) -> Folder {
    let d = std::env::temp_dir().join(format!("dp ทดสอบ {} {} {name}", std::process::id(), COUNT.fetch_add(1, Relaxed)));
    std::fs::create_dir_all(&d).unwrap();
    Folder(d)
}

pub struct Web {
    pub port: u16,
    pub hits: Arc<AtomicUsize>,
}

pub fn web(reply: impl Fn(&str, &str) -> Vec<u8> + Send + Sync + 'static) -> Web {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (port, hits, reply) = (l.local_addr().unwrap().port(), Arc::new(AtomicUsize::new(0)), Arc::new(reply));
    let seen = hits.clone();
    std::thread::spawn(move || {
        for s in l.incoming().map_while(Result::ok) {
            let (seen, reply) = (seen.clone(), reply.clone());
            std::thread::spawn(move || answer(s, &seen, &*reply));
        }
    });
    Web { port, hits }
}

fn answer(mut s: TcpStream, seen: &AtomicUsize, reply: &dyn Fn(&str, &str) -> Vec<u8>) {
    let (mut head, mut r) = (String::new(), BufReader::new(s.try_clone().unwrap()));
    while r.read_line(&mut head).is_ok_and(|n| n > 2) {}
    let long = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length: ").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
    let mut body = vec![0; long];
    r.read_exact(&mut body).unwrap();
    seen.fetch_add(1, Relaxed);
    let _ = s.write_all(&reply(&head, &String::from_utf8_lossy(&body)));
}

pub fn page(code: u16, body: &[u8]) -> Vec<u8> {
    [format!("HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes(), body].concat()
}

fn docker_root() -> &'static Path {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(r"target\fake docker {}", std::process::id()));
        let bin = root.join(r"Docker\Docker\resources\bin");
        std::fs::create_dir_all(&bin).unwrap();
        let made = std::process::Command::new("rustc").args(["--edition", "2024", "-o"]).arg(bin.join("docker.exe")).arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake/docker.rs")).output().unwrap();
        assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
        unsafe { std::env::set_var("ProgramFiles", &root) };
        root
    })
}

pub struct Rig {
    pub kit: Kit,
    pub dir: Folder,
    _env: RwLockReadGuard<'static, ()>,
}

pub fn free_port() -> u16 {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    loop {
        let port = 21000 + (NEXT.fetch_add(1, Relaxed) + std::process::id() as usize) % 20000;
        if TcpListener::bind(("127.0.0.1", port as u16)).is_ok() {
            return port as u16;
        }
    }
}

pub fn docker(name: &str, rules: &str) -> Rig {
    docker_at(name, rules, free_port())
}

pub fn docker_at(name: &str, rules: &str, port: u16) -> Rig {
    let env = ENV.read().unwrap_or_else(|e| e.into_inner());
    let dir = folder(name);
    std::fs::write(docker_root().join(port.to_string()), dir.to_str().unwrap()).unwrap();
    std::fs::write(dir.join("docker.rules"), rules).unwrap();
    std::fs::write(dir.join("compose.yml"), "x").unwrap();
    let kit = Kit { dir: dir.to_path_buf(), port };
    assert!(crate::kit::docker_exe().unwrap().starts_with(docker_root()));
    Rig { kit, dir, _env: env }
}

impl Rig {
    pub fn rules(&self, rules: &str) {
        std::fs::write(self.dir.join("docker.rules"), rules).unwrap();
        let _ = std::fs::remove_file(self.dir.join("docker.log"));
    }

    pub fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("docker.log")).unwrap_or_default().lines().filter_map(|l| l.split_once('\t').map(|(_, a)| a.to_string())).collect()
    }

    pub fn asked(&self, what: &str) -> usize {
        self.log().iter().filter(|l| l.contains(what)).count()
    }
}

pub static SHOWN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
pub static YES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn show(what: &str) {
    SHOWN.lock().unwrap().push(what.into());
}

pub fn shown(what: &str) -> usize {
    SHOWN.lock().unwrap().iter().filter(|s| s.contains(what)).count()
}
