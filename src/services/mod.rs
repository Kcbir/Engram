//! Application state and services
//!
//! Engram Memory Infrastructure - Open Source Edition
//! Copyright 2024 Aniate Labs (Kabir Murjani)
//! Licensed under the Apache License, Version 2.0
//!
//! ARCHITECTURE:
//! - Rust API Server (this crate) - handles HTTP, routing
//! - Python ML Service (ml.py) - GLiNER + spaCy + Nomic embeddings
//! - Redis - session storage, graph persistence

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use anyhow::Result;

use engram_core::{SessionHandle, ReasoningEngine};
use crate::config::Config;
use crate::services::redis::RedisService;
use crate::services::rate_limiter::RateLimiterService;
use crate::services::circuit_breaker::CircuitBreaker;
use crate::services::metrics::Metrics;
use crate::services::ml_client::MLClient;

// Core services
pub mod redis;
pub mod rate_limiter;
pub mod circuit_breaker;
pub mod metrics;
pub mod background;

// Knowledge graph
pub mod memory_node;
pub mod regex_extractor;
pub mod graph_storage;
pub mod multihop;

// ML service client (calls Python ml.py)
pub mod ml_client;

/// Shared application state
pub struct AppState {
    pub config: Config,
    /// Redis for session persistence
    pub redis: Option<RedisService>,
    /// ML service client (GLiNER + spaCy + Nomic)
    pub ml: Option<MLClient>,
    /// In-memory graph sessions (hot cache)
    pub sessions: RwLock<HashMap<String, SessionHandle>>,
    /// Reasoning engine (stateless, shared)
    pub reasoning: ReasoningEngine,
    /// Rate limiter
    pub rate_limiter: Arc<RateLimiterService>,
    /// Metrics collection
    pub metrics: Arc<Metrics>,
    /// Circuit breaker for Redis
    pub redis_circuit: Arc<CircuitBreaker>,
}

impl AppState {
    pub async fn new(config: &Config) -> Result<Self> {
        // Initialize Redis if credentials provided
        let redis = if !config.redis_url.is_empty() {
            match RedisService::new(&config.redis_url, &config.redis_token, &config.redis_prefix) {
                Ok(r) => {
                    match r.ping().await {
                        Ok(true) => {
                            tracing::info!("✅ Redis connected");
                            Some(r)
                        }
                        _ => {
                            tracing::warn!("⚠️ Redis ping failed, using in-memory mode");
                            None
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("⚠️ Redis init failed: {}, using in-memory mode", e);
                    None
                }
            }
        } else {
            tracing::info!("📦 No Redis credentials, using in-memory mode");
            None
        };
        
        // Initialize circuit breaker for Redis
        let redis_circuit = Arc::new(CircuitBreaker::new(
            5,
            2,
            std::time::Duration::from_secs(30)
        ));
        
        // Initialize rate limiter
        let rate_limiter = Arc::new(RateLimiterService::new());
        
        // Initialize metrics
        let metrics = Arc::new(Metrics::new());
        
        // Start background cleanup task
        rate_limiter::start_rate_limiter_cleanup(rate_limiter.clone()).await;
        
        // Start TTL cleanup for sessions
        let redis_clone = redis.clone();
        background::start_background_tasks(redis_clone).await;
        
        // Initialize ML client (connects to Python ml.py service)
        let ml = match MLClient::new() {
            Ok(client) => {
                match client.health().await {
                    Ok(h) if h.status == "ok" => {
                        tracing::info!("✅ ML service connected (GLiNER: {}, spaCy: {}, Nomic: {})",
                            h.gliner_ready, h.spacy_ready, h.nomic_ready);
                        Some(client)
                    }
                    Ok(_) => {
                        tracing::warn!("⚠️ ML service not healthy, using regex-only mode");
                        Some(client)
                    }
                    Err(e) => {
                        tracing::warn!("⚠️ ML service not available: {}, using regex-only mode", e);
                        Some(client)
                    }
                }
            }
            Err(e) => {
                tracing::warn!("⚠️ ML client init failed: {}, using regex-only mode", e);
                None
            }
        };
        
        Ok(Self {
            config: config.clone(),
            redis,
            ml,
            sessions: RwLock::new(HashMap::new()),
            reasoning: ReasoningEngine::new(),
            rate_limiter,
            redis_circuit,
            metrics,
        })
    }

    /// Get or create a session graph
    pub async fn get_session(&self, session_id: &str) -> Result<SessionHandle> {
        // Try to load from Redis first (source of truth)
        if let Some(ref redis) = self.redis {
            if let Some(graph_data) = redis.get_graph(session_id).await? {
                let mut session = SessionHandle::new(session_id, self.config.max_nodes_per_session);
                session.load_from_json(&graph_data);
                tracing::debug!("Loaded session {} from Redis", session_id);
                return Ok(session);
            }
        }

        // Create new session
        tracing::debug!("Creating new session {}", session_id);
        Ok(SessionHandle::new(session_id, self.config.max_nodes_per_session))
    }

    /// Save session to Redis (write-through)
    pub async fn save_session(&self, session_id: &str, session: &SessionHandle) -> Result<()> {
        if let Some(ref redis) = self.redis {
            let graph_json = session.to_json();
            redis.set_graph(session_id, &graph_json, self.config.session_ttl_secs).await?;
            tracing::debug!("Saved session {} to Redis", session_id);
        }
        Ok(())
    }
}
