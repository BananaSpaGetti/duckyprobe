// SPDX-FileCopyrightText: 2026 BananaSpaGetti
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7: see NOTICE

fn main() {
    println!("cargo:rerun-if-changed=version.txt");
    println!("cargo:rerun-if-changed=payload.zip");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=loader/WebView2Loader.def");
    let version = std::fs::read_to_string("version.txt").expect("version.txt");
    println!("cargo:rustc-env=DP_VERSION={}", version.trim());
    assert!(std::path::Path::new("payload.zip").exists(), "run build.cmd, it packs the kit first");
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico").set("ProductName", "DuckyProbe").set("FileDescription", "DuckyProbe").set("LegalCopyright", "© 2026 BananaSpaGetti, based on ARTEX by Autumn-27, BaaRai and contributors, AGPL-3.0");
    r.compile().expect("resources");
}
