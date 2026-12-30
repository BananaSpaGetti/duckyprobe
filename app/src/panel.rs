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
