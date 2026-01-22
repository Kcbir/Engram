//! Engram API Server - Open Source Edition
//!
//! Memory infrastructure for AI systems.
//!
//! Copyright 2024 Aniate Labs (Kabir Murjani)
//! Licensed under the Apache License, Version 2.0
//!
//! ARCHITECTURE:
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                     YOUR LLM APPLICATION                        │
//! │                    (Claude, GPT, Llama, etc.)                   │
//! └────────────────────────────┬────────────────────────────────────┘
//!                              │ HTTP API calls
//!                              ▼
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                      ENGRAM API (Rust)                          │
//! │                       Port 8080                                 │
//! │                                                                 │
//! │  /memory/*   - Persistent memory storage                        │
//! │  /session/*  - Session-based conversations                      │
//! └────────────────────────────┬────────────────────────────────────┘
//!                              │ HTTP calls to ML service
//!                              ▼
//! ┌─────────────────────────────────────────────────────────────────┐
//! │                     ML SERVICE (Python)                         │
//! │                       Port 8081                                 │
//! │                                                                 │
//! │  GLiNER  ─ Entity extraction                                    │
//! │  spaCy   ─ Linguistic analysis                                  │
//! │  Nomic   ─ 256-dim embeddings for semantic search               │
//! └─────────────────────────────────────────────────────────────────┘

mod config;
mod routes;
mod services;
mod error;

use axum::{
    Router,
    routing::{get, post},
};
use tower_http::{
    cors::CorsLayer,
    trace::TraceLayer,
    compression::CompressionLayer,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use std::sync::Arc;

pub use config::Config;
pub use services::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Load environment
    dotenvy::dotenv().ok();

    // Initialize logging
    let env = std::env::var("RUST_ENV").unwrap_or_else(|_| "development".to_string());
    
    if env == "production" {
        tracing_subscriber::registry()
            .with(tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "engram_api=info,tower_http=info".into()))
            .with(tracing_subscriber::fmt::layer().json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "engram_api=debug,tower_http=debug".into()))
            .with(tracing_subscriber::fmt::layer())
            .init();
    }

    // Load configuration
    let config = Config::from_env()?;
    tracing::info!("Starting Engram API on {}:{}", config.host, config.port);

    // Initialize application state
    let state = Arc::new(AppState::new(&config).await?);

    // Build router
    let app = Router::new()
        // Health check
        .route("/health", get(routes::health))
        
        // Memory endpoints - Persistent knowledge storage
        .route("/memory", post(routes::create_memory))
        .route("/memory", get(routes::list_memories))
        .route("/memory/:memory_name/store", post(routes::store_to_memory))
        .route("/memory/:memory_name/query", post(routes::query_memory))
        .route("/memory/:memory_name/graph", get(routes::get_memory_graph))
        
        // Session endpoints - Conversation sessions
        .route("/session", post(routes::create_session))
        .route("/session", get(routes::list_sessions))
        .route("/session/:session_uid/ingest", post(routes::ingest_to_session))
        .route("/session/:session_uid/query", post(routes::query_session))
        .route("/session/:session_uid/graph", get(routes::get_session_graph))
        
        // Middleware
        .layer(TraceLayer::new_for_http())
        .layer(CompressionLayer::new())
        .layer(CorsLayer::permissive())
        .with_state(state);

    // Start server
    let addr = format!("{}:{}", config.host, config.port);
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!("✅ Engram API listening on {}", addr);
    
    // Graceful shutdown
    let shutdown_signal = async {
        tokio::signal::ctrl_c().await.ok();
        tracing::info!("Shutting down...");
    };
    
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal)
        .await?;
    
    Ok(())
}
