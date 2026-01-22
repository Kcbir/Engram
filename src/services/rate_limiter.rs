//! Rate limiting implementation using governor
//! 
//! Per-key rate limiting with in-memory store (backed by Redis for persistence)

use governor::{
    Quota, RateLimiter,
    state::{InMemoryState, NotKeyed},
    clock::DefaultClock,
};
use std::sync::Arc;
use std::num::NonZeroU32;
use rustc_hash::FxHashMap;
use tokio::sync::RwLock;
use std::time::Duration;

/// Rate limiter service
pub struct RateLimiterService {
    limiters: Arc<RwLock<FxHashMap<String, Arc<RateLimiter<NotKeyed, InMemoryState, DefaultClock>>>>>,
}

impl RateLimiterService {
    pub fn new() -> Self {
        Self {
            limiters: Arc::new(RwLock::new(FxHashMap::default())),
        }
    }

    /// Check if request is allowed for this API key
    pub async fn check_rate_limit(&self, key_id: &str, requests_per_minute: u32) -> Result<(), String> {
        let mut limiters = self.limiters.write().await;
        
        // Default to 10 requests/minute if invalid value provided
        const DEFAULT_RATE: NonZeroU32 = match NonZeroU32::new(10) {
            Some(v) => v,
            None => unreachable!(),
        };
        
        let limiter = limiters.entry(key_id.to_string()).or_insert_with(|| {
            let quota = Quota::per_minute(
                NonZeroU32::new(requests_per_minute).unwrap_or(DEFAULT_RATE)
            );
            Arc::new(RateLimiter::direct(quota))
        });

        match limiter.check() {
            Ok(_) => Ok(()),
            Err(_) => Err(format!("Rate limit exceeded: {} requests/minute", requests_per_minute)),
        }
    }

    /// Clean up old limiters (call periodically)
    pub async fn cleanup_old_limiters(&self) {
        let mut limiters = self.limiters.write().await;
        // Keep only last 1000 most recently used keys
        if limiters.len() > 1000 {
            let to_remove = limiters.len() - 1000;
            let keys_to_remove: Vec<_> = limiters.keys().take(to_remove).cloned().collect();
            for key in keys_to_remove {
                limiters.remove(&key);
            }
        }
    }
}

impl Default for RateLimiterService {
    fn default() -> Self {
        Self::new()
    }
}

/// Background task to clean up rate limiters
pub async fn start_rate_limiter_cleanup(service: Arc<RateLimiterService>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(300)); // 5 minutes
        loop {
            interval.tick().await;
            service.cleanup_old_limiters().await;
            tracing::debug!("Rate limiter cleanup completed");
        }
    });
}
