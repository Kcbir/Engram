//! Background Tasks
//!
//! TTL enforcement and cleanup jobs for sessions
//!
//! Copyright 2024 Aniate Labs (Kabir Murjani)
//! Licensed under the Apache License, Version 2.0

use std::sync::Arc;
use tokio::time::{interval, Duration};
use crate::services::redis::RedisService;

/// Start the session TTL cleanup background job
/// Redis sessions have their own TTL and will auto-expire,
/// but we track cleanup for metrics
pub async fn start_session_cleanup(_redis: Option<Arc<RedisService>>) {
    tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(300)); // Every 5 minutes
        
        loop {
            ticker.tick().await;
            // Redis sessions have their own TTL and will auto-expire
            // GETEX refreshes TTL on access, so inactive sessions will auto-expire
            tracing::debug!("TTL cleanup tick: Redis handles expiration automatically");
        }
    });
}

/// Start all background tasks
pub async fn start_background_tasks(redis: Option<RedisService>) {
    let redis_arc = redis.map(Arc::new);
    
    // Start session cleanup
    start_session_cleanup(redis_arc).await;
    
    tracing::info!("✅ Background tasks started");
}
