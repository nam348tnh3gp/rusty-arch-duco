use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::{
    env,
    error::Error,
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpStream, ToSocketAddrs},
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MINER_NAME: &str = "RustMiner";
const POOL_URL: &str = "https://server.duinocoin.com/getPool";
/// Thứ tự tìm config (nếu không có tham số / biến DUCO_CONFIG).
/// File trên phân vùng EFI cho phép sửa từ Windows sau khi ghi ảnh.
const CONFIG_PATHS: [&str; 3] = [
    "/boot/efi/duco-config.yml",
    "/etc/duco-miner/config.yml",
    "config.yml",
];

type BoxErr = Box<dyn Error + Send + Sync>;

#[derive(Clone, Deserialize)]
struct Config {
    username: String,
    #[serde(default)]
    mining_key: String,
    #[serde(default = "default_difficulty")]
    difficulty: String,
    #[serde(default = "default_rig")]
    rig_identifier: String,
    /// 0 = dùng toàn bộ nhân CPU
    #[serde(default)]
    thread_count: usize,
}

fn default_difficulty() -> String {
    "LOW".into()
}
fn default_rig() -> String {
    "RustRig".into()
}

#[derive(Deserialize)]
struct PoolInfo {
    ip: String,
    port: u16,
}

#[derive(Default)]
struct Stats {
    accepted: AtomicU64,
    rejected: AtomicU64,
    hashes: AtomicU64,
}

fn format_hashrate(h: f64) -> String {
    if h >= 1e9 {
        format!("{:.2} GH/s", h / 1e9)
    } else if h >= 1e6 {
        format!("{:.2} MH/s", h / 1e6)
    } else if h >= 1e3 {
        format!("{:.2} kH/s", h / 1e3)
    } else {
        format!("{:.2} H/s", h)
    }
}

fn decode_hex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

/// Tìm nonce sao cho SHA1(base + nonce) == target. Không cấp phát trong vòng lặp.
fn solve(base: &[u8], target: &[u8], diff: u32) -> (Option<u32>, u64) {
    if target.len() != 20 {
        return (None, 0);
    }
    let mut prefix = Sha1::new();
    prefix.update(base);
    let max = diff.saturating_mul(100);
    let mut buf = [0u8; 10];
    for nonce in 0..=max {
        let mut n = nonce;
        let mut i = buf.len();
        loop {
            i -= 1;
            buf[i] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        let mut h = prefix.clone();
        h.update(&buf[i..]);
        if h.finalize().as_slice() == target {
            return (Some(nonce), nonce as u64 + 1);
        }
    }
    (None, max as u64 + 1)
}

fn get_pool() -> Result<String, BoxErr> {
    let p: PoolInfo = ureq::get(POOL_URL)
        .timeout(Duration::from_secs(10))
        .call()?
        .into_json()?;
    Ok(format!("{}:{}", p.ip, p.port))
}

fn read_line(r: &mut impl BufRead, line: &mut String) -> Result<(), BoxErr> {
    line.clear();
    if r.read_line(line)? == 0 {
        return Err("server đóng kết nối".into());
    }
    Ok(())
}

fn session(
    cfg: &Config,
    idx: usize,
    mtid: u32,
    stats: &Stats,
    verbose: bool,
    progressed: &mut bool,
) -> Result<(), BoxErr> {
    let addr = get_pool()?;
    let sa = addr.to_socket_addrs()?.next().ok_or("địa chỉ pool không hợp lệ")?;
    let stream = TcpStream::connect_timeout(&sa, Duration::from_secs(10))?;
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    stream.set_nodelay(true)?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    let mut line = String::new();

    read_line(&mut reader, &mut line)?;
    println!("[worker{idx}] đã kết nối {addr} (server v{})", line.trim());

    let job_req = format!("JOB,{},{},{}\n", cfg.username, cfg.difficulty, cfg.mining_key);
    loop {
        writer.write_all(job_req.as_bytes())?;
        read_line(&mut reader, &mut line)?;
        let parts: Vec<&str> = line.trim().split(',').collect();
        if parts.len() != 3 {
            return Err(format!("server trả lời lạ: {:?}", line.trim()).into());
        }
        let (Some(target), Ok(diff)) = (decode_hex(parts[1]), parts[2].parse::<u32>()) else {
            return Err(format!("job không hợp lệ: {:?}", line.trim()).into());
        };

        let t0 = Instant::now();
        let (nonce, tried) = solve(parts[0].as_bytes(), &target, diff);
        stats.hashes.fetch_add(tried, Relaxed);
        let Some(nonce) = nonce else { continue };
        let secs = t0.elapsed().as_secs_f64().max(1e-6);
        let hashrate = nonce as f64 / secs;

        let msg = format!(
            "{nonce},{hashrate:.2},{MINER_NAME},{},{mtid}\n",
            cfg.rig_identifier
        );
        writer.write_all(msg.as_bytes())?;
        read_line(&mut reader, &mut line)?;
        let fb = line.trim();
        *progressed = true;
        if fb == "GOOD" || fb == "BLOCK" {
            stats.accepted.fetch_add(1, Relaxed);
            if verbose {
                println!("[worker{idx}] ✅ {fb} | {}", format_hashrate(hashrate));
            }
        } else if let Some(reason) = fb.strip_prefix("BAD") {
            stats.rejected.fetch_add(1, Relaxed);
            println!("[worker{idx}] ❌ bị từ chối{reason}");
        } else {
            println!("[worker{idx}] ℹ️ {fb}");
        }
    }
}

fn worker(cfg: Arc<Config>, idx: usize, mtid: u32, stats: Arc<Stats>, verbose: bool) {
    let mut backoff = 2u64;
    loop {
        let mut progressed = false;
        if let Err(e) = session(&cfg, idx, mtid, &stats, verbose, &mut progressed) {
            eprintln!("[worker{idx}] ⚠️ {e}; thử lại sau {backoff}s");
        }
        thread::sleep(Duration::from_secs(backoff));
        backoff = if progressed { 2 } else { (backoff * 2).min(60) };
    }
}

fn find_config() -> Result<PathBuf, BoxErr> {
    if let Some(p) = env::args().nth(1).or_else(|| env::var("DUCO_CONFIG").ok()) {
        return Ok(p.into());
    }
    CONFIG_PATHS
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
        .ok_or_else(|| format!("không tìm thấy config ({})", CONFIG_PATHS.join(", ")).into())
}

fn main() -> Result<(), BoxErr> {
    let path = find_config()?;
    let mut cfg: Config = serde_yaml::from_str(&fs::read_to_string(&path)?)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if cfg.username.trim().is_empty() {
        return Err("username trong config đang trống".into());
    }
    if cfg.thread_count == 0 {
        cfg.thread_count = thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    }
    println!(
        "config: {} | user: {} | {} luồng | độ khó {}",
        path.display(),
        cfg.username,
        cfg.thread_count,
        cfg.difficulty
    );

    let mtid = 10_000
        + SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos() % 90_000)
            .unwrap_or(0);
    let verbose = env::var_os("DUCO_VERBOSE").is_some();
    let stats = Arc::new(Stats::default());
    let cfg = Arc::new(cfg);

    for i in 0..cfg.thread_count {
        let (c, s) = (cfg.clone(), stats.clone());
        thread::Builder::new()
            .name(format!("worker{i}"))
            .spawn(move || worker(c, i, mtid, s, verbose))?;
    }

    let (mut last, mut last_h) = (Instant::now(), 0u64);
    loop {
        thread::sleep(Duration::from_secs(30));
        let h = stats.hashes.load(Relaxed);
        let rate = (h - last_h) as f64 / last.elapsed().as_secs_f64();
        println!(
            "📊 {} | tốt {} / xấu {}",
            format_hashrate(rate),
            stats.accepted.load(Relaxed),
            stats.rejected.load(Relaxed)
        );
        last = Instant::now();
        last_h = h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solve_finds_nonce() {
        for want in [0u32, 7, 123, 4567, 9999] {
            let base = "abcdef0123456789abcdef0123456789abcdef01";
            let mut h = Sha1::new();
            h.update(base.as_bytes());
            h.update(want.to_string().as_bytes());
            let target = h.finalize();
            assert_eq!(solve(base.as_bytes(), &target, 100).0, Some(want));
        }
        assert_eq!(solve(b"x", &[0u8; 20], 1).0, None);
    }

    #[test]
    fn hex() {
        assert_eq!(decode_hex("00ff"), Some(vec![0, 255]));
        assert_eq!(decode_hex("0"), None);
        assert_eq!(decode_hex("zz"), None);
    }
}
