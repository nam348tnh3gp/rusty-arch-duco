mod algorithm;
mod config;
mod miner;
mod pool;
mod ui;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use colored::*;

use config::Config;
use miner::SharedStats;

static SHUTDOWN: AtomicBool = AtomicBool::new(false);

fn main() {
    // Graceful Ctrl+C
    ctrlc::set_handler(|| {
        SHUTDOWN.store(true, Ordering::Relaxed);
        eprintln!("\n{}", "Interrupt received — shutting down...".yellow());
    }).expect("install ctrl-c handler");

    // `--setup`: run the first-time wizard only (used by `arch-duco-setup`), then exit
    if std::env::args().any(|a| a == "--setup") {
        config::run_wizard();
        return;
    }

    // Load / create config
    let mut cfg = Config::load();
    if cfg.username.is_empty() {
        cfg = config::run_wizard();
    }

    // Banner
    ui::print_greeting(&cfg);

    // Fetch pool
    ui::pretty_print("Searching for best pool...", "info", "net0");
    let pool = pool::fetch_pool();
    ui::pretty_print(
        &format!("Connected to: {} ({}:{})", pool.name, pool.ip, pool.port),
        "success", "net0");

    // Shared state
    let threads = (cfg.threads as usize).clamp(1, 16);
    let mut hashrates = Vec::with_capacity(threads);
    for _ in 0..threads {
        hashrates.push(AtomicU64::new(0));
    }

    let stats = Arc::new(SharedStats {
        accept: AtomicU64::new(0),
        reject: AtomicU64::new(0),
        blocks: AtomicU64::new(0),
        hashrates,
        start_time: Instant::now(),
        single_miner_id: rand::random::<u32>() % 2812,
    });

    // Spawn workers
    let mut handles = Vec::with_capacity(threads);
    for i in 0..threads {
        let cfg_t = cfg.clone();
        let pool_t = pool.clone();
        let stats_t = Arc::clone(&stats);
        handles.push(thread::spawn(move || {
            miner::mine_thread(i, cfg_t, pool_t, stats_t);
        }));
    }

    // Wait for shutdown
    loop {
        if SHUTDOWN.load(Ordering::Relaxed) {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(500));
    }

    let accepts = stats.accept.load(Ordering::Relaxed);
    let rejects = stats.reject.load(Ordering::Relaxed);
    let blocks  = stats.blocks.load(Ordering::Relaxed);
    println!(
        "{} Accepted {} ∙ Rejected {} ∙ Blocks {}",
        "Final:".green().bold(), accepts, rejects, blocks);
    // Workers will exit on next socket timeout / disconnect
    std::process::exit(0);
}
