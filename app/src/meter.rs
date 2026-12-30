use crate::net;
use std::collections::{HashMap, HashSet, VecDeque};

const WINDOW: f64 = 6.0;

pub fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1e6;
    if mb < 1000.0 { format!("{mb:.0} MB") } else { format!("{:.2} GB", mb / 1000.0) }
}

#[derive(Default)]
pub struct Speed(VecDeque<(f64, u64)>);

impl Speed {
    pub fn mark(&mut self, at: f64, bytes: u64) {
        self.0.push_back((at, bytes));
        while self.0.len() > 2 && at - self.0[1].0 >= WINDOW {
            self.0.pop_front();
        }
    }

    pub fn text(&self) -> String {
        match (self.0.front(), self.0.back()) {
            (Some(a), Some(b)) if b.0 - a.0 >= 0.5 => format!(" · {:.1} MB/s", b.1.saturating_sub(a.1) as f64 / 1e6 / (b.0 - a.0)),
            _ => String::new(),
        }
    }
}

#[derive(Default)]
pub struct Sizes {
    layers: HashMap<String, u64>,
    here: HashSet<String>,
}

impl Sizes {
    pub fn look_up(refs: &[&str]) -> Sizes {
        let found: Option<Vec<_>> = refs.iter().map(|r| layers(r)).collect();
        Sizes { layers: found.unwrap_or_default().into_iter().flatten().collect(), here: HashSet::new() }
    }

    #[cfg(test)]
    pub fn of(list: &[(&str, u64)]) -> Sizes {
        Sizes { layers: list.iter().map(|(a, b)| (a.to_string(), *b)).collect(), here: HashSet::new() }
    }

    pub fn have(&mut self, layer: &str) {
        self.here.insert(layer.into());
    }

    pub fn total(&self) -> u64 {
        self.layers.iter().filter(|(l, _)| !self.here.contains(*l)).map(|(_, n)| n).sum()
    }
}

fn layers(image: &str) -> Option<Vec<(String, u64)>> {
    let (host, rest) = image.split_once('/')?;
    let (name, digest) = rest.split_once('@')?;
    let pass = net::call("GET", &format!("https://{host}/token?scope=repository:{name}:pull"), &[], None, 10).ok()?.json();
    let headers = [
        ("Authorization", format!("Bearer {}", pass["token"].as_str()?)),
        ("Accept", "application/vnd.oci.image.manifest.v1+json, application/vnd.docker.distribution.manifest.v2+json".to_string()),
    ];
    let sheet = net::call("GET", &format!("https://{host}/v2/{name}/manifests/{digest}"), &headers, None, 10).ok()?.json();
    sheet["layers"].as_array()?.iter().map(|l| Some((l["digest"].as_str()?.strip_prefix("sha256:")?.get(..12)?.to_string(), l["size"].as_u64()?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_is_that_of_the_last_seconds() {
        let mut s = Speed::default();
        assert_eq!(s.text(), "");
        s.mark(0.0, 0);
        assert_eq!(s.text(), "");
        for i in 1..=10 {
            s.mark(i as f64, i * 8_000_000);
        }
        assert_eq!(s.text(), " · 8.0 MB/s");
        for i in 11..=20 {
            s.mark(i as f64, 80_000_000);
        }
        assert_eq!(s.text(), " · 0.0 MB/s");
    }

    #[test]
    fn sizes_read_well() {
        assert_eq!((size(0), size(340_400_000), size(2_900_000_000)), ("0 MB".into(), "340 MB".into(), "2.90 GB".into()));
    }
}
