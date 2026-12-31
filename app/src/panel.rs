// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

use crate::kit::Kit;
use crate::net;
use std::time::Duration;

pub fn wait(kit: &Kit) -> Result<(), String> {
    for _ in 0..180 {
        if net::call("GET", &format!("{}/api/auth/status", kit.address()), &[], None, 5).is_ok_and(|a| a.ok()) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Err("DuckyProbe did not answer within 3 minutes.".into())
}

pub fn setup_token(kit: &Kit) -> Result<String, String> {
    let log = kit.engine(&["docker", "compose", "logs", "--no-log-prefix", "artex"]).text;
    let mark = "Setup token for the /setup page:";
    log.lines().rev().find_map(|l| l.split_once(mark)).and_then(|(_, t)| t.split_whitespace().next()).map(String::from).ok_or("Could not find the setup token.".into())
}

pub fn open_local_ai(kit: &Kit, port: u16) -> Result<(), String> {
    let r = kit.engine(&["sh", "/box/local-ai.sh", &port.to_string()]);
    if r.ok { wait(kit) } else { Err(r.text) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;

    #[test]
    fn waits_until_the_panel_is_ready() {
        let n = std::sync::atomic::AtomicUsize::new(0);
        let w = fake::web(move |head, _| fake::page(if head.starts_with("GET /api/auth/status ") && n.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 0 { 200 } else { 502 }, b"{}"));
        let r = fake::docker_at("wait", "local-ai.sh 77|1||no such port", w.port);
        assert_eq!(wait(&r.kit), Ok(()));
        assert_eq!(w.hits.load(std::sync::atomic::Ordering::Relaxed), 2);
        assert_eq!(open_local_ai(&r.kit, 11434), Ok(()));
        assert_eq!(r.asked("sh /box/local-ai.sh 11434"), 1);
        assert_eq!(open_local_ai(&r.kit, 77), Err("no such port".into()));
    }

    #[test]
    fn takes_the_newest_setup_token() {
        let r = fake::docker("token", "logs|0|a\\n10:00 Setup token for the /setup page: first\\nb\\nSetup token for the /setup page: second and more\\nc\\n");
        assert_eq!(setup_token(&r.kit), Ok("second".into()));
        for none in ["logs|0|nothing", "logs|0|Setup token for the /setup page:   ", "logs|1||daemon gone"] {
            r.rules(none);
            assert_eq!(setup_token(&r.kit), Err("Could not find the setup token.".into()));
        }
    }
}
