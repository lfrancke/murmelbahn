//! Limits on looking up course codes the database does not have yet. Such a
//! lookup makes this server ask the Ravensburger API, so a client enumerating
//! codes would otherwise send requests to a third party in our name.

use axum::http::HeaderMap;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Downloads one client may start per minute.
const DOWNLOADS_PER_MINUTE: f64 = 10.0;
/// How long a code Ravensburger does not know is answered without asking again.
const MISS_TTL: Duration = Duration::from_secs(60 * 60);
/// Most remembered misses; the oldest are forgotten first.
const MAX_MISSES: usize = 10_000;
/// Most tracked clients; idle ones are forgotten first.
const MAX_CLIENTS: usize = 10_000;

/// The client a request comes from: the first address the proxy forwards.
pub fn client_key(headers: &HeaderMap) -> String {
    headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

#[derive(Default)]
pub struct DownloadGuard {
    buckets: Mutex<HashMap<String, (f64, Instant)>>,
    misses: Mutex<HashMap<String, Instant>>,
}

impl DownloadGuard {
    /// Takes a download token from the client's bucket, or says how many
    /// seconds to wait.
    pub fn allow(&self, client: &str, now: Instant) -> Result<(), u64> {
        let mut buckets = self.buckets.lock().expect("bucket lock is not poisoned");
        if buckets.len() >= MAX_CLIENTS {
            buckets.retain(|_, (_, at)| now.duration_since(*at) < Duration::from_secs(600));
        }
        let (tokens, at) = buckets
            .entry(client.to_string())
            .or_insert((DOWNLOADS_PER_MINUTE, now));
        *tokens = (*tokens
            + now.saturating_duration_since(*at).as_secs_f64() * DOWNLOADS_PER_MINUTE / 60.0)
            .min(DOWNLOADS_PER_MINUTE);
        *at = now;
        if *tokens >= 1.0 {
            *tokens -= 1.0;
            Ok(())
        } else {
            Err(((1.0 - *tokens) * 60.0 / DOWNLOADS_PER_MINUTE).ceil() as u64)
        }
    }

    /// Whether Ravensburger recently said it does not know `code`.
    pub fn is_known_miss(&self, code: &str, now: Instant) -> bool {
        let misses = self.misses.lock().expect("miss lock is not poisoned");
        misses
            .get(code)
            .is_some_and(|at| now.saturating_duration_since(*at) < MISS_TTL)
    }

    pub fn remember_miss(&self, code: &str, now: Instant) {
        let mut misses = self.misses.lock().expect("miss lock is not poisoned");
        if misses.len() >= MAX_MISSES {
            misses.retain(|_, at| now.saturating_duration_since(*at) < MISS_TTL);
            if misses.len() >= MAX_MISSES {
                if let Some(oldest) = misses
                    .iter()
                    .min_by_key(|(_, at)| **at)
                    .map(|(k, _)| k.clone())
                {
                    misses.remove(&oldest);
                }
            }
        }
        misses.insert(code.to_string(), now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_gets_ten_downloads_a_minute() {
        let guard = DownloadGuard::default();
        let now = Instant::now();
        for _ in 0..10 {
            assert!(guard.allow("1.2.3.4", now).is_ok());
        }
        let wait = guard.allow("1.2.3.4", now).unwrap_err();
        assert!(wait >= 1);
        assert!(
            guard.allow("5.6.7.8", now).is_ok(),
            "other clients are not affected"
        );
        assert!(guard.allow("1.2.3.4", now + Duration::from_secs(7)).is_ok());
    }

    #[test]
    fn misses_are_remembered_for_an_hour() {
        let guard = DownloadGuard::default();
        let now = Instant::now();
        assert!(!guard.is_known_miss("ABCDEFGHIJ", now));
        guard.remember_miss("ABCDEFGHIJ", now);
        assert!(guard.is_known_miss("ABCDEFGHIJ", now + Duration::from_secs(3599)));
        assert!(!guard.is_known_miss("ABCDEFGHIJ", now + Duration::from_secs(3601)));
    }

    #[test]
    fn remembered_misses_stay_bounded() {
        let guard = DownloadGuard::default();
        let now = Instant::now();
        for i in 0..MAX_MISSES + 5 {
            guard.remember_miss(
                &format!("CODE{i:06}"),
                now + Duration::from_millis(i as u64),
            );
        }
        assert!(guard.misses.lock().unwrap().len() <= MAX_MISSES);
    }

    #[test]
    fn the_first_forwarded_address_is_the_client() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", "9.9.9.9, 10.0.0.1".parse().unwrap());
        assert_eq!(client_key(&headers), "9.9.9.9");
        assert_eq!(client_key(&HeaderMap::new()), "unknown");
    }
}
