use sha1::{Digest, Sha1};
use std::time::{Duration, Instant};

/// Decode a hex string to bytes (returns None on invalid input).
fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 { return None; }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

/// Ported from Python `Algorithms.DUCOS1` (pure SHA1 path).
///
/// Python semantics we must replicate:
///   base_hash = sha1(last_h)                  # internal state after "last_h"
///   for nonce: h = base_hash.copy()           # clone STATE, not digest
///              h.update(str(nonce))
///              h.hexdigest() == exp_h ?
///
/// In Rust `Sha1::finalize()` consumes self, so we keep the un-finalized
/// hasher and `clone()` it each iteration.
pub fn ducos1(last_h: &str, exp_h: &str, diff: u64, eff: f64) -> (u64, f64) {
    let start = Instant::now();

    // ⚠ Do NOT finalize here — we need the *state* after processing last_h.
    let mut base_hasher = Sha1::new();
    base_hasher.update(last_h.as_bytes());

    // Pre-decode the target digest once (bytes compare is faster than hex).
    let expected = match hex_decode(exp_h) {
        Some(v) => v,
        None => return (0, 0.0),
    };

    let max_nonce = 100u64.saturating_mul(diff).saturating_add(1); // 0..=100*diff
    let sleep_dur = Duration::from_secs_f64(eff / 100.0);

    for nonce in 0..max_nonce {
        let mut h = base_hasher.clone(); // <-- the fix
        h.update(nonce.to_string().as_bytes());
        let digest = h.finalize();

        if digest.as_slice() == expected.as_slice() {
            let elapsed = start.elapsed().as_secs_f64();
            let hashrate = if elapsed > 0.0 { nonce as f64 / elapsed } else { 0.0 };
            return (nonce, hashrate);
        }

        // Python: `if eff != 0 and nonce % 5000 == 0: sleep(eff/100)`
        if eff != 0.0 && nonce % 5000 == 0 {
            std::thread::sleep(sleep_dur);
        }
    }

    (0, 0.0)
}
