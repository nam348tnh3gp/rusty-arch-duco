use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::algorithm::ducos1;
use crate::config::{Config, VER};
use crate::pool::{Connection, Pool};
use crate::ui;

pub struct SharedStats {
    pub accept: AtomicU64,
    pub reject: AtomicU64,
    pub blocks: AtomicU64,
    /// One slot per thread. Stores `f64::to_bits(hashrate)`.
    pub hashrates: Vec<AtomicU64>,
    pub start_time: Instant,
    pub single_miner_id: u32,
}

fn intensity_to_eff(intensity: u32) -> f64 {
    match intensity {
        90..=98 => 0.005,
        70..=89 => 0.1,
        50..=69 => 0.8,
        30..=49 => 1.8,
        1..=29  => 3.0,
        _       => 0.0, // 99/100 (and 0) → no throttle
    }
}

pub fn mine_thread(id: usize, cfg: Config, pool: Pool, stats: Arc<SharedStats>) {
    ui::pretty_print(
        &format!("Mining thread {} starting (intensity {}%)", id, cfg.intensity),
        "success", &format!("sys{}", id));

    loop {
        if let Err(e) = run_worker(id, &cfg, &pool, &stats) {
            ui::pretty_print(
                &format!("Worker {}: {}, reconnecting in 5s", id, e),
                "error", &format!("net{}", id));
            thread::sleep(Duration::from_secs(5));
        }
    }
}

fn run_worker(
    id: usize, cfg: &Config, pool: &Pool, stats: &SharedStats,
) -> std::io::Result<()> {
    let mut conn = Connection::open(pool, cfg.soc_timeout)?;

    // Read the server version string
    let _ver = conn.recv(5)?;

    if id == 0 {
        conn.send("MOTD")?;
        if let Ok(motd) = conn.recv(512) {
            ui::pretty_print(&format!("MOTD: {}", motd.replace('\n', "\n\t")), "success", "net0");
        }
    }

    let eff = intensity_to_eff(cfg.intensity);
    let mut last_report = Instant::now();
    let mut last_shares: u64 = 0;

    loop {
        // Request a job
        let job_req = format!(
            "JOB,{},{},{},", cfg.username, cfg.start_diff, cfg.mining_key);
        conn.send(&job_req)?;
        let job = conn.recv(128)?;
        let parts: Vec<&str> = job.split(',').collect();
        if parts.len() != 3 {
            ui::pretty_print(
                &format!("Worker {}: bad job response: {}", id, job),
                "warning", &format!("net{}", id));
            thread::sleep(Duration::from_secs(3));
            continue;
        }
        let (last_h, exp_h) = (parts[0], parts[1]);
        let diff: u64 = parts[2].parse().unwrap_or(1);

        // Mine
        let t0 = Instant::now();
        let (nonce, hashrate) = ducos1(last_h, exp_h, diff, eff);
        let computetime = t0.elapsed().as_secs_f64();

        // Store hashrate (bit-cast f64 → u64)
        stats.hashrates[id].store(hashrate.to_bits(), Ordering::Relaxed);
        let total_hashrate: f64 = stats.hashrates.iter()
            .map(|h| f64::from_bits(h.load(Ordering::Relaxed)))
            .sum();

        // Submit
        let payload = format!(
            "{},{},Arch-Duco PC Miner {},{},,{}",
            nonce, hashrate, VER, cfg.identifier, stats.single_miner_id);
        conn.send(&payload)?;

        let t1 = Instant::now();
        let feedback = conn.recv(128)?;
        let ping_ms = t1.elapsed().as_secs_f64() * 1000.0;
        let fb_parts: Vec<&str> = feedback.split(',').collect();
        let fb = fb_parts[0];

        match fb {
            "GOOD" => {
                let a = stats.accept.fetch_add(1, Ordering::Relaxed) + 1;
                let r = stats.reject.load(Ordering::Relaxed);
                ui::share_print(id, "accept", a, r, hashrate, total_hashrate,
                                computetime, diff, ping_ms, None);
            }
            "BLOCK" => {
                let a = stats.accept.fetch_add(1, Ordering::Relaxed) + 1;
                stats.blocks.fetch_add(1, Ordering::Relaxed);
                let r = stats.reject.load(Ordering::Relaxed);
                ui::share_print(id, "block", a, r, hashrate, total_hashrate,
                                computetime, diff, ping_ms, None);
            }
            "BAD" => {
                stats.reject.fetch_add(1, Ordering::Relaxed);
                let a = stats.accept.load(Ordering::Relaxed);
                let r = stats.reject.load(Ordering::Relaxed);
                let cause = fb_parts.get(1).copied();
                ui::share_print(id, "reject", a, r, hashrate, total_hashrate,
                                computetime, diff, ping_ms, cause);
            }
            other => {
                ui::pretty_print(
                    &format!("Worker {}: unknown feedback: {}", id, other),
                    "warning", &format!("net{}", id));
            }
        }

        // Periodic report from worker 0 only
        if id == 0 && last_report.elapsed().as_secs() >= cfg.report_sec {
            let accepts = stats.accept.load(Ordering::Relaxed);
            let elapsed = last_report.elapsed().as_secs();
            let blocks  = stats.blocks.load(Ordering::Relaxed);
            let total_hr: f64 = stats.hashrates.iter()
                .map(|h| f64::from_bits(h.load(Ordering::Relaxed)))
                .sum();
            let uptime = stats.start_time.elapsed().as_secs();
            ui::periodic_report(
                elapsed,
                accepts - last_shares,
                blocks,
                total_hr,
                uptime,
            );
            last_report = Instant::now();
            last_shares = accepts;
        }
    }
}
