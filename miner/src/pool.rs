use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Pool {
    pub ip: String,
    pub port: u16,
    pub name: String,
}

/// Repeatedly fetches the "best" pool from the official API (blocking).
pub fn fetch_pool() -> Pool {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("reqwest client");

    let mut retry: u64 = 1;
    loop {
        match client
            .get("https://server.duinocoin.com/getPool")
            .send()
            .and_then(|r| r.json::<serde_json::Value>())
        {
            Ok(v) if v["success"].as_bool() == Some(true) => {
                return Pool {
                    ip: v["ip"].as_str().unwrap_or("").to_string(),
                    port: v["port"].as_u64().unwrap_or(0) as u16,
                    name: v["name"].as_str().unwrap_or("unknown").to_string(),
                };
            }
            Ok(v) => {
                let msg = v["message"].as_str().unwrap_or("no response");
                crate::ui::pretty_print(
                    &format!("Pool API: {}, retrying in {}s", msg, retry * 2),
                    "warning", "net0");
            }
            Err(e) => {
                crate::ui::pretty_print(
                    &format!("Pool API error: {}, retrying in {}s", e, retry * 2),
                    "error", "net0");
            }
        }
        std::thread::sleep(Duration::from_secs(retry * 2));
        retry = (retry + 1).min(60);
    }
}

/// Wrapper around the pool TCP socket.
pub struct Connection {
    stream: TcpStream,
}

impl Connection {
    pub fn open(pool: &Pool, soc_timeout: u64) -> std::io::Result<Self> {
        let addr = format!("{}:{}", pool.ip, pool.port);
        let stream = TcpStream::connect(&addr)?;
        stream.set_read_timeout(Some(Duration::from_secs(soc_timeout)))?;
        stream.set_write_timeout(Some(Duration::from_secs(soc_timeout)))?;
        Ok(Self { stream })
    }

    pub fn send(&mut self, msg: &str) -> std::io::Result<()> {
        self.stream.write_all(msg.as_bytes())
    }

    /// Mirrors `Client.recv(limit)` — reads up to `limit` bytes, trims trailing newline.
    pub fn recv(&mut self, limit: usize) -> std::io::Result<String> {
        let mut buf = vec![0u8; limit];
        let n = self.stream.read(&mut buf)?;
        if n == 0 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof, "connection closed"));
        }
        let s = String::from_utf8_lossy(&buf[..n])
            .trim_end_matches('\n')
            .to_string();
        Ok(s)
    }
}
