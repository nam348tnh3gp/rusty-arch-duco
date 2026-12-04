use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

pub const VER: &str = "0.0.1";
pub const DATA_DIR: &str = "Duino-Coin Arch-Duco PC Miner 0.0.1";
pub const SETTINGS_FILE: &str = "Settings.toml";
pub const DEFAULT_SOC_TIMEOUT: u64 = 10;
pub const DEFAULT_REPORT_SEC: u64 = 300;

/// Data directory: `$DUCO_DATA_DIR` if set (used by the systemd service and
/// `arch-duco-setup`), otherwise the default folder next to the working dir.
pub fn data_dir() -> String {
    std::env::var("DUCO_DATA_DIR")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DATA_DIR.to_string())
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Config {
    pub username: String,
    pub mining_key: String,
    pub intensity: u32,
    pub threads: u32,
    pub start_diff: String,
    pub identifier: String,
    pub algorithm: String,
    pub soc_timeout: u64,
    pub report_sec: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            username: String::new(),
            mining_key: "None".into(),
            intensity: 95,
            threads: num_cpus::get().max(1) as u32,
            start_diff: "MEDIUM".into(),
            identifier: "None".into(),
            algorithm: "DUCO-S1".into(),
            soc_timeout: DEFAULT_SOC_TIMEOUT,
            report_sec: DEFAULT_REPORT_SEC,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        let path = Path::new(&data_dir()).join(SETTINGS_FILE);
        if path.exists() {
            if let Ok(s) = fs::read_to_string(&path) {
                if let Ok(cfg) = toml::from_str(&s) {
                    return cfg;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> io::Result<()> {
        fs::create_dir_all(data_dir())?;
        let s = toml::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
        fs::write(Path::new(&data_dir()).join(SETTINGS_FILE), s)
    }
}

fn prompt(msg: &str) -> String {
    print!("{}", msg);
    io::stdout().flush().ok();
    let mut s = String::new();
    // EOF (no terminal attached, e.g. systemd): stop instead of looping forever
    if io::stdin().read_line(&mut s).map(|n| n == 0).unwrap_or(true) {
        eprintln!("\nNo input available. Run `arch-duco-setup` in a terminal.");
        std::process::exit(1);
    }
    s.trim().to_string()
}

/// Runs the first-time config wizard.
pub fn run_wizard() -> Config {
    println!("\n== Duino-Coin Arch-Duco PC Miner first-time setup ==\n");

    let username = loop {
        let u = prompt("Username: ");
        if u.is_empty() {
            println!("Username cannot be empty, try again.");
            continue;
        }
        match reqwest::blocking::Client::new()
            .get(format!("https://server.duinocoin.com/users/{}", u))
            .timeout(std::time::Duration::from_secs(DEFAULT_SOC_TIMEOUT))
            .send()
            .and_then(|r| r.json::<serde_json::Value>())
        {
            Ok(v) if v["success"].as_bool() == Some(true) => break u,
            Ok(_) => println!("Invalid username (not registered)."),
            Err(e) => println!("Network error: {}", e),
        }
    };

    let key = prompt("Mining key (leave empty if none): ");
    let mining_key = if key.is_empty() { "None".into() } else { key };

    let intensity_in = prompt("Intensity (1-100, default 95): ");
    let intensity = intensity_in
        .parse::<u32>()
        .ok()
        .map(|x| x.clamp(1, 100))
        .unwrap_or(95);

    let cpu = num_cpus::get() as u32;
    let threads_in = prompt(&format!("Threads (1-{}, default {}): ", cpu.max(1), cpu.max(1)));
    let threads = threads_in
        .parse::<u32>()
        .ok()
        .map(|x| x.clamp(1, 16))
        .unwrap_or(cpu.min(16));

    println!("Start difficulty:\n1 - Low\n2 - Medium\n3 - Network");
    let start_diff = match prompt("Choose (default 2): ").as_str() {
        "1" => "LOW".to_string(),
        "3" => "NET".to_string(),
        _   => "MEDIUM".to_string(),
    };

    let rig = prompt("Custom rig identifier? (y/N): ");
    let identifier = if rig.eq_ignore_ascii_case("y") {
        prompt("Rig name: ")
    } else {
        "None".into()
    };

    let cfg = Config {
        username,
        mining_key,
        intensity,
        threads,
        start_diff,
        identifier,
        algorithm: "DUCO-S1".into(),
        soc_timeout: DEFAULT_SOC_TIMEOUT,
        report_sec: DEFAULT_REPORT_SEC,
    };

    if let Err(e) = cfg.save() {
        eprintln!("Failed to save config: {}", e);
    } else {
        println!("Config saved to {}/{}\n", data_dir(), SETTINGS_FILE);
    }
    cfg
}
