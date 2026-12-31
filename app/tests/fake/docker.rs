use std::io::Write;

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>().join(" ");
    let root = std::env::current_exe().unwrap().ancestors().nth(5).unwrap().to_path_buf();
    let port = std::env::var("PANEL_PORT").expect("PANEL_PORT");
    let dir = std::path::PathBuf::from(std::fs::read_to_string(root.join(port)).expect("not a test kit"));
    let log = dir.join("docker.log");
    let past = std::fs::read_to_string(&log).unwrap_or_default();
    let rules = std::fs::read_to_string(dir.join("docker.rules")).unwrap_or_default();
    let (mut code, mut hit) = (0, "-".to_string());
    for (i, rule) in rules.lines().enumerate() {
        let f: Vec<&str> = rule.split('|').collect();
        let times = f.get(4).and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
        let used = past.lines().filter(|l| l.split('\t').next() == Some(&i.to_string())).count();
        if rule.is_empty() || !args.contains(f[0]) || used >= times {
            continue;
        }
        code = f[1].parse().unwrap();
        hit = i.to_string();
        print!("{}", f.get(2).unwrap_or(&"").replace("\\n", "\n"));
        eprint!("{}", f.get(3).unwrap_or(&"").replace("\\n", "\n"));
        break;
    }
    std::fs::OpenOptions::new().create(true).append(true).open(&log).unwrap().write_all(format!("{hit}\t{}\n", args.replace('\n', " ")).as_bytes()).unwrap();
    std::process::exit(code);
}
