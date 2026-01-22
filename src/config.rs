//! Configuration management for Engram
//!
//! Copyright 2024 Aniate Labs (Kabir Murjani)
//! Licensed under the Apache License, Version 2.0

use anyhow::Result;

#[derive(Clone, Debug)]
pub struct Config {
    /// Server host
    pub host: String,
    /// Server port
    pub port: u16,
    
    /// Redis URL (Upstash REST or standard Redis)
    pub redis_url: String,
    /// Redis Token (for Upstash REST API)
    pub redis_token: String,
    /// Redis key prefix
    pub redis_prefix: String,
    /// Session TTL in seconds (default: 7 days)
    pub session_ttl_secs: u64,
    
    /// Groq API key for LLM integration (optional)
    pub groq_api_key: Option<String>,
    
    /// Maximum nodes per session graph
    pub max_nodes_per_session: usize,
    /// Maximum facts to extract per message
    pub max_facts_per_message: usize,
    
    /// Consistency score threshold - BELOW THIS = HALLUCINATION BLOCKED
    pub consistency_threshold: f64,
    /// Minimum confidence for facts
    pub min_fact_confidence: f64,
    /// Multi-hop depth for reasoning
    pub reasoning_hops: usize,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        let redis_url = std::env::var("REDIS_URL")
            .or_else(|_| std::env::var("UPSTASH_REDIS_REST_URL"))
            .unwrap_or_else(|_| "http://localhost:6379".to_string());
        
        let redis_token = std::env::var("REDIS_TOKEN")
            .or_else(|_| std::env::var("UPSTASH_REDIS_REST_TOKEN"))
            .unwrap_or_default();
        
        Ok(Self {
            host: std::env::var("ENGRAM_HOST")
                .or_else(|_| std::env::var("BIND_HOST"))
                .unwrap_or_else(|_| "0.0.0.0".to_string()),
            port: std::env::var("PORT")
                .unwrap_or_else(|_| "8080".to_string())
                .parse()?,
            
            redis_url,
            redis_token,
            redis_prefix: std::env::var("REDIS_PREFIX")
                .unwrap_or_else(|_| "engram".to_string()),
            session_ttl_secs: std::env::var("SESSION_TTL_SECS")
                .unwrap_or_else(|_| "604800".to_string()) // 7 days
                .parse()?,
            
            groq_api_key: std::env::var("GROQ_API_KEY").ok(),
            
            max_nodes_per_session: std::env::var("MAX_NODES_PER_SESSION")
                .unwrap_or_else(|_| "1000".to_string())
                .parse()?,
            max_facts_per_message: std::env::var("MAX_FACTS_PER_MESSAGE")
                .unwrap_or_else(|_| "20".to_string())
                .parse()?,
            
            // Hallucination blocking thresholds
            consistency_threshold: std::env::var("CONSISTENCY_THRESHOLD")
                .unwrap_or_else(|_| "0.6".to_string())
                .parse()?,
            min_fact_confidence: std::env::var("MIN_FACT_CONFIDENCE")
                .unwrap_or_else(|_| "0.5".to_string())
                .parse()?,
            reasoning_hops: std::env::var("REASONING_HOPS")
                .unwrap_or_else(|_| "2".to_string())
                .parse()?,
        })
    }
}
