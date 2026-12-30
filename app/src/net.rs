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

fn agent(seconds: u64, redirects: u32) -> Agent {
    Agent::config_builder()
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
    let mut res = agent(seconds, 0).run(req).map_err(|e| e.to_string())?;
    let code = res.status().as_u16();
    let body = res.body_mut().with_config().limit(20 << 20).read_to_string().map_err(|e| e.to_string())?;
    Ok(Answer { code, body })
}

pub fn download(url: &str, limit: u64, seen: &dyn Fn(u64)) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut res = agent(900, 5).get(url).header("User-Agent", "duckyprobe-kit").call().map_err(|e| e.to_string())?;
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
