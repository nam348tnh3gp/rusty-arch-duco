use chrono::Local;
use colored::*;

pub fn pretty_print(msg: &str, state: &str, sender: &str) {
    let now = Local::now().format("%H:%M:%S").to_string();
    let tag = format!(" {} ", sender);
    let tagged = if sender.starts_with("net") {
        tag.on_blue().white().bold()
    } else if sender.starts_with("cpu") {
        tag.on_yellow().black().bold()
    } else {
        tag.on_green().black().bold()
    };

    let body = match state {
        "success" => msg.trim().green(),
        "info"    => msg.trim().blue(),
        "error"   => msg.trim().red(),
        _         => msg.trim().yellow(),
    };

    println!("{} {} {}", now.dimmed(), tagged, body);
}

pub fn get_prefix(symbol: &str, val: f64, accuracy: usize) -> String {
    if val >= 1e12 {
        format!("{:.*} T{}", accuracy, val / 1e12, symbol)
    } else if val >= 1e9 {
        format!("{:.*} G{}", accuracy, val / 1e9, symbol)
    } else if val >= 1e6 {
        format!("{:.*} M{}", accuracy, val / 1e6, symbol)
    } else if val >= 1e3 {
        format!("{} k{}", (val / 1e3).round() as i64, symbol)
    } else {
        format!("{} {}", val.round() as i64, symbol)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn share_print(
    id: usize,
    share_type: &str,
    accept: u64,
    reject: u64,
    thread_hashrate: f64,
    total_hashrate: f64,
    computetime: f64,
    diff: u64,
    ping_ms: f64,
    reject_cause: Option<&str>,
) {
    let now = Local::now().format("%H:%M:%S").to_string();
    let th  = get_prefix("H/s", thread_hashrate, 2);
    let tot = get_prefix("H/s", total_hashrate, 1);

    let (label, color) = match share_type {
        "accept" => ("Accepted", "green"),
        "block"  => ("BLOCK found", "yellow"),
        _        => ("Rejected", "red"),
    };

    let mut body = format!("cpu{} ⛏ {} ", id, label);
    if let Some(c) = reject_cause {
        body.push_str(&format!("({}) ", c));
    }
    let pct = if accept + reject > 0 {
        accept * 100 / (accept + reject)
    } else {
        0
    };
    body.push_str(&format!(
        "{}/{} ({}%) ∙ {:04.1}s ∙ {} (total {}) @ diff {} ∙ ping {}ms",
        accept, accept + reject, pct,
        computetime, th, tot, diff, ping_ms as i64
    ));

    let colored = match color {
        "green"  => body.green(),
        "yellow" => body.yellow(),
        _        => body.red(),
    };
    println!("{} {}", now.dimmed(), colored);
}

pub fn periodic_report(elapsed: u64, shares: u64, blocks: u64, hashrate: f64, uptime_secs: u64) {
    let up = format_uptime(uptime_secs);
    println!(
        "{}",
        format!(
            "── Report ({}s) ── {} shares ({:.1}/s) ∙ {} blocks ∙ {} (total) ∙ uptime {} ──",
            elapsed,
            shares,
            shares as f64 / elapsed.max(1) as f64,
            blocks,
            get_prefix("H/s", hashrate, 2),
            up
        )
        .cyan()
    );
}

fn format_uptime(secs: u64) -> String {
    if secs >= 7200 { format!("{} hours", secs / 3600) }
    else if secs >= 3600 { "1 hour".into() }
    else if secs >= 120 { format!("{} minutes", secs / 60) }
    else if secs >= 60 { "1 minute".into() }
    else { format!("{} seconds", secs) }
}

pub fn print_greeting(cfg: &crate::config::Config) {
    let b = " ‖ ".yellow().dimmed();
    let title = format!("Duino-Coin Arch-Duco PC Miner ({})", crate::config::VER);
    println!("{} {}", b, title.yellow().bold());
    println!("{} {}", b, "https://github.com/nam348tnh3gp/rusty-arch-duco".dimmed().yellow());
    println!("{} CPU: {}x threads (intensity {}%)", b,
             cfg.threads.to_string().yellow().bold(),
             cfg.intensity.to_string().yellow().bold());
    println!("{} Algorithm: {}{} @ {}", b,
             cfg.algorithm.yellow().bold(), " ⚙".yellow(), cfg.start_diff);
    if cfg.identifier != "None" {
        println!("{} Rig: {}", b, cfg.identifier.yellow().bold());
    }
    println!("{} Config: {}/{}", b, crate::config::data_dir(), crate::config::SETTINGS_FILE);
    println!("{} Hello, {}!", b, cfg.username.yellow().bold());
    println!();
}
