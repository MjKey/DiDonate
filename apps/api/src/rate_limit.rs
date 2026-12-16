use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::http::HeaderMap;

use crate::error::ApiError;

#[derive(Debug)]
struct Bucket {
    count: u32,
    window_start: Instant,
}

#[derive(Debug, Default)]
pub struct RateLimiter {
    buckets: Mutex<HashMap<String, Bucket>>,
}

impl RateLimiter {
    pub fn check(&self, key: &str, max_requests: u32, window: Duration) -> Result<(), ApiError> {
        let now = Instant::now();
        let mut guard = self
            .buckets
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        if guard.len() > 10_000 {
            guard.retain(|_, bucket| now.duration_since(bucket.window_start) < window);
        }

        let entry = guard.entry(key.to_owned()).or_insert(Bucket {
            count: 0,
            window_start: now,
        });

        if now.duration_since(entry.window_start) >= window {
            entry.count = 0;
            entry.window_start = now;
        }

        if entry.count >= max_requests {
            return Err(ApiError::TooManyRequests);
        }

        entry.count += 1;
        Ok(())
    }
}

pub fn client_ip_from_headers(headers: &HeaderMap) -> String {
    if let Some(real_ip) = headers
        .get("x-real-ip")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return real_ip.to_owned();
    }

    if let Some(xff) = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.split(',').next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return xff.to_owned();
    }

    "unknown".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_limiter_blocks_after_limit() {
        let limiter = RateLimiter::default();
        let w = Duration::from_secs(60);
        assert!(limiter.check("ip1", 2, w).is_ok());
        assert!(limiter.check("ip1", 2, w).is_ok());
        assert!(limiter.check("ip1", 2, w).is_err());
        assert!(limiter.check("ip2", 2, w).is_ok());
    }
}
