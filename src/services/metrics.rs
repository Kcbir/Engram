//! Metrics collection for monitoring
//!
//! Simple in-memory metrics - can be exported to Prometheus

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use serde::Serialize;

#[derive(Debug, Clone)]
pub struct Metrics {
    // Request counters
    pub total_requests: Arc<AtomicU64>,
    pub successful_requests: Arc<AtomicU64>,
    pub failed_requests: Arc<AtomicU64>,
    
    // Endpoint specific (current API)
    pub memory_requests: Arc<AtomicU64>,
    pub session_requests: Arc<AtomicU64>,
    pub chat_requests: Arc<AtomicU64>,
    pub query_requests: Arc<AtomicU64>,
    
    // Performance
    pub total_latency_ms: Arc<AtomicU64>,
    pub groq_calls: Arc<AtomicU64>,
    pub groq_failures: Arc<AtomicU64>,
    
    // Rate limiting
    pub rate_limited_requests: Arc<AtomicU64>,
    
    // Circuit breaker
    pub circuit_breaker_open: Arc<AtomicU64>,
}

impl Default for Metrics {
    fn default() -> Self {
        Self::new()
    }
}

impl Metrics {
    pub fn new() -> Self {
        Self {
            total_requests: Arc::new(AtomicU64::new(0)),
            successful_requests: Arc::new(AtomicU64::new(0)),
            failed_requests: Arc::new(AtomicU64::new(0)),
            memory_requests: Arc::new(AtomicU64::new(0)),
            session_requests: Arc::new(AtomicU64::new(0)),
            chat_requests: Arc::new(AtomicU64::new(0)),
            query_requests: Arc::new(AtomicU64::new(0)),
            total_latency_ms: Arc::new(AtomicU64::new(0)),
            groq_calls: Arc::new(AtomicU64::new(0)),
            groq_failures: Arc::new(AtomicU64::new(0)),
            rate_limited_requests: Arc::new(AtomicU64::new(0)),
            circuit_breaker_open: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn record_request(&self, endpoint: &str, success: bool, latency_ms: u64) {
        self.total_requests.fetch_add(1, Ordering::Relaxed);
        
        if success {
            self.successful_requests.fetch_add(1, Ordering::Relaxed);
        } else {
            self.failed_requests.fetch_add(1, Ordering::Relaxed);
        }
        
        self.total_latency_ms.fetch_add(latency_ms, Ordering::Relaxed);
        
        // Match current API endpoints
        if endpoint.starts_with("/memory") {
            if endpoint.contains("/query") {
                self.query_requests.fetch_add(1, Ordering::Relaxed);
            } else {
                self.memory_requests.fetch_add(1, Ordering::Relaxed);
            }
        } else if endpoint.starts_with("/session") {
            if endpoint.contains("/chat") {
                self.chat_requests.fetch_add(1, Ordering::Relaxed);
            } else {
                self.session_requests.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

    pub fn record_groq_call(&self, success: bool) {
        self.groq_calls.fetch_add(1, Ordering::Relaxed);
        if !success {
            self.groq_failures.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn record_rate_limit(&self) {
        self.rate_limited_requests.fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_circuit_breaker_open(&self) {
        self.circuit_breaker_open.fetch_add(1, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            total_requests: self.total_requests.load(Ordering::Relaxed),
            successful_requests: self.successful_requests.load(Ordering::Relaxed),
            failed_requests: self.failed_requests.load(Ordering::Relaxed),
            memory_requests: self.memory_requests.load(Ordering::Relaxed),
            session_requests: self.session_requests.load(Ordering::Relaxed),
            chat_requests: self.chat_requests.load(Ordering::Relaxed),
            query_requests: self.query_requests.load(Ordering::Relaxed),
            avg_latency_ms: {
                let total = self.total_requests.load(Ordering::Relaxed);
                if total > 0 {
                    self.total_latency_ms.load(Ordering::Relaxed) / total
                } else {
                    0
                }
            },
            groq_calls: self.groq_calls.load(Ordering::Relaxed),
            groq_failures: self.groq_failures.load(Ordering::Relaxed),
            groq_success_rate: {
                let calls = self.groq_calls.load(Ordering::Relaxed);
                if calls > 0 {
                    let failures = self.groq_failures.load(Ordering::Relaxed);
                    ((calls - failures) as f64 / calls as f64) * 100.0
                } else {
                    100.0
                }
            },
            rate_limited_requests: self.rate_limited_requests.load(Ordering::Relaxed),
            circuit_breaker_open: self.circuit_breaker_open.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct MetricsSnapshot {
    pub total_requests: u64,
    pub successful_requests: u64,
    pub failed_requests: u64,
    pub memory_requests: u64,
    pub session_requests: u64,
    pub chat_requests: u64,
    pub query_requests: u64,
    pub avg_latency_ms: u64,
    pub groq_calls: u64,
    pub groq_failures: u64,
    pub groq_success_rate: f64,
    pub rate_limited_requests: u64,
    pub circuit_breaker_open: u64,
}
