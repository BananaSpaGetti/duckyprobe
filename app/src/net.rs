// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

use serde_json::Value;
use std::time::Duration;
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub struct Answer {
    pub code: u16,
    pub body: String,
}

impl Answer {
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.code)
    }

    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or(Value::Null)
    }
}

fn agent(url: &str, seconds: u64, redirects: u32) -> Agent {
    let setup = Agent::config_builder();
    let setup = if url.starts_with("http://127.0.0.1:") { setup.proxy(None) } else { setup };
    setup
        .timeout_global(Some(Duration::from_secs(seconds)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .max_redirects(redirects)
        .max_redirects_will_error(false)
        .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build())
        .build()
        .into()
}

pub fn call(method: &str, url: &str, headers: &[(&str, String)], body: Option<&Value>, seconds: u64) -> Result<Answer, String> {
    let mut req = ureq::http::Request::builder().method(method).uri(url).header("User-Agent", "duckyprobe-kit");
    for (k, v) in headers {
        req = req.header(*k, v);
    }
    let text = body.map(|b| b.to_string()).unwrap_or_default();
    if body.is_some() {
        req = req.header("Content-Type", "application/json");
    }
    let req = req.body(text).map_err(|e| e.to_string())?;
    let mut res = agent(url, seconds, 0).run(req).map_err(|e| e.to_string())?;
    let code = res.status().as_u16();
    let body = res.body_mut().with_config().limit(20 << 20).read_to_string().map_err(|e| e.to_string())?;
    Ok(Answer { code, body })
}

pub fn download(url: &str, limit: u64, seen: &dyn Fn(u64)) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut res = agent(url, 900, 5).get(url).header("User-Agent", "duckyprobe-kit").call().map_err(|e| e.to_string())?;
    if res.status().as_u16() != 200 {
        return Err(format!("The download was refused (code {}).", res.status().as_u16()));
    }
    let mut from = res.body_mut().with_config().limit(limit).reader();
    let mut all = Vec::new();
    let mut part = vec![0u8; 1 << 16];
    loop {
        let n = from.read(&mut part).map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(all);
        }
        all.extend_from_slice(&part[..n]);
        seen(all.len() as u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;

    #[test]
    fn a_call_sends_the_body_and_reads_any_code() {
        let w = fake::web(|head, body| fake::page(if head.starts_with("POST /ok ") { 201 } else { 503 }, format!("{{\"got\":{body},\"thai\":\"ไทย\",\"key\":{}}}", head.contains("X-A: b") || head.contains("x-a: b")).as_bytes()));
        let at = |p: &str| format!("http://127.0.0.1:{}/{p}", w.port);
        let a = call("POST", &at("ok"), &[("X-A", "b".into())], Some(&serde_json::json!({ "a": "ก" })), 5).unwrap();
        assert!(a.ok());
        assert_eq!(a.json(), serde_json::json!({ "got": { "a": "ก" }, "thai": "ไทย", "key": true }));
        let a = call("GET", &at("no"), &[], None, 5).unwrap();
        assert_eq!((a.ok(), a.code, a.json()), (false, 503, Value::Null));
        assert!(call("GET", "http://127.0.0.1:1/", &[], None, 5).is_err());
        assert!(call("GET", "not an address", &[], None, 5).is_err());
        assert!(call("GET", &at("ok"), &[("bad\nname", "x".into())], None, 5).is_err());
    }

    #[test]
    fn a_call_does_not_follow_to_another_place() {
        let w = fake::web(|_, _| b"HTTP/1.1 302 X\r\nLocation: /next\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec());
        assert_eq!(call("GET", &format!("http://127.0.0.1:{}/", w.port), &[], None, 5).unwrap().code, 302);
        assert_eq!(w.hits.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn a_silent_server_does_not_hold_the_call() {
        let w = fake::web(|_, _| {
            std::thread::sleep(Duration::from_secs(8));
            Vec::new()
        });
        let t = std::time::Instant::now();
        assert!(call("GET", &format!("http://127.0.0.1:{}/", w.port), &[], None, 1).is_err());
        assert!(t.elapsed() < Duration::from_secs(6));
    }

    #[test]
    fn a_download_stops_at_its_limit() {
        let w = fake::web(|_, _| fake::page(200, &[7; 100_000]));
        let url = format!("http://127.0.0.1:{}/", w.port);
        let seen = std::cell::Cell::new(0);
        assert_eq!(download(&url, 100_001, &|n| seen.set(n)).unwrap().len(), 100_000);
        assert_eq!(seen.get(), 100_000);
        assert!(download(&url, 50_000, &|_| {}).is_err());
    }

    #[test]
    fn a_proxy_of_the_pc_is_not_asked_for_this_pc() {
        let _env = fake::ENV.write().unwrap_or_else(|e| e.into_inner());
        let w = fake::web(|_, _| fake::page(200, b"{}"));
        let keep = std::env::var_os("HTTP_PROXY");
        unsafe { std::env::set_var("HTTP_PROXY", "http://127.0.0.1:1") };
        let got = call("GET", &format!("http://127.0.0.1:{}/", w.port), &[], None, 5);
        unsafe { keep.map_or_else(|| std::env::remove_var("HTTP_PROXY"), |v| std::env::set_var("HTTP_PROXY", v)) };
        assert_eq!(got.map(|a| a.code), Ok(200));
    }
}
