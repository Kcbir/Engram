//! ML Service Client
//!
//! Calls the unified Python ML service (ml.py) which provides:
//! - GLiNER2: Entity extraction
//! - spaCy: Linguistic analysis  
//! - Nomic: 256-dim embeddings for semantic search
//!
//! The ML service runs on port 8081.

use anyhow::{Result, anyhow};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const ML_SERVICE_URL: &str = "http://127.0.0.1:8081";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

// ============================================================================
// Request/Response Types
// ============================================================================

/// Entity extraction request
#[derive(Debug, Serialize)]
pub struct ExtractRequest {
    pub text: String,
}

/// Extracted entity
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Entity {
    pub text: String,
    #[serde(rename = "type")]
    pub entity_type: String,
    pub confidence: f64,
    pub start: usize,
    pub end: usize,
    pub source: String, // "gliner", "spacy", "regex"
}

/// Extracted Subject-Predicate-Object triple
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Triple {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub confidence: f64,
}

/// Extraction response
#[derive(Debug, Deserialize)]
pub struct ExtractResponse {
    pub entities: Vec<Entity>,
    pub predicates: Vec<String>,
    pub noun_chunks: Vec<String>,
    #[serde(default)]
    pub triples: Vec<Triple>,
    pub processing_time_ms: u64,
}

/// Embedding request
#[derive(Debug, Serialize)]
pub struct EmbedRequest {
    pub texts: Vec<String>,
}

/// Embedding response
#[derive(Debug, Deserialize)]
pub struct EmbedResponse {
    pub embeddings: Vec<Vec<f32>>,
    pub dimensions: usize,
}

/// Semantic search request
#[derive(Debug, Serialize)]
pub struct SemanticSearchRequest {
    pub query: String,
    pub candidates: Vec<CandidateText>,
    pub top_k: usize,
}

#[derive(Debug, Serialize)]
pub struct CandidateText {
    pub id: String,
    pub text: String,
}

/// Semantic search result
#[derive(Debug, Deserialize)]
pub struct SemanticSearchResult {
    pub id: String,
    pub score: f64,
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct SemanticSearchResponse {
    pub results: Vec<SemanticSearchResult>,
}

/// Health check response
#[derive(Debug, Deserialize)]
pub struct MLHealthResponse {
    pub status: String,
    pub gliner_ready: bool,
    pub spacy_ready: bool,
    pub nomic_ready: bool,
}

// ============================================================================
// ML Client
// ============================================================================

#[derive(Clone)]
pub struct MLClient {
    client: Client,
    base_url: String,
}

impl MLClient {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .pool_max_idle_per_host(10)
            .build()?;
        
        let base_url = std::env::var("ML_SERVICE_URL")
            .unwrap_or_else(|_| ML_SERVICE_URL.to_string());
        
        Ok(Self { client, base_url })
    }
    
    /// Check if ML service is healthy
    pub async fn health(&self) -> Result<MLHealthResponse> {
        let resp = self.client
            .get(format!("{}/health", self.base_url))
            .send()
            .await?;
        
        if !resp.status().is_success() {
            return Err(anyhow!("ML service unhealthy"));
        }
        
        Ok(resp.json().await?)
    }
    
    /// Extract entities from text using GLiNER + spaCy
    pub async fn extract(&self, text: &str) -> Result<ExtractResponse> {
        let req = ExtractRequest {
            text: text.to_string(),
        };
        
        let resp = self.client
            .post(format!("{}/extract", self.base_url))
            .json(&req)
            .send()
            .await?;
        
        if !resp.status().is_success() {
            let err = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Extraction failed: {}", err));
        }
        
        Ok(resp.json().await?)
    }
    
    /// Generate embeddings using Nomic
    pub async fn embed(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>> {
        let req = EmbedRequest { texts };
        
        let resp = self.client
            .post(format!("{}/embed", self.base_url))
            .json(&req)
            .send()
            .await?;
        
        if !resp.status().is_success() {
            let err = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Embedding failed: {}", err));
        }
        
        let result: EmbedResponse = resp.json().await?;
        Ok(result.embeddings)
    }
    
    /// Embed a single text
    pub async fn embed_one(&self, text: &str) -> Result<Vec<f32>> {
        let embeddings = self.embed(vec![text.to_string()]).await?;
        embeddings.into_iter().next()
            .ok_or_else(|| anyhow!("No embedding returned"))
    }
    
    /// Semantic search: find most relevant candidates for a query
    pub async fn semantic_search(
        &self,
        query: &str,
        candidates: &[(String, String, String)], // (id, text, entity_type)
        top_k: usize,
    ) -> Result<Vec<(String, String, String, f32)>> { // (id, text, entity_type, score)
        let req = SemanticSearchRequest {
            query: query.to_string(),
            candidates: candidates.iter()
                .map(|(id, text, _)| CandidateText { id: id.clone(), text: text.clone() })
                .collect(),
            top_k,
        };
        
        let resp = self.client
            .post(format!("{}/semantic_search", self.base_url))
            .json(&req)
            .send()
            .await?;
        
        if !resp.status().is_success() {
            let err = resp.text().await.unwrap_or_default();
            return Err(anyhow!("Semantic search failed: {}", err));
        }
        
        let result: SemanticSearchResponse = resp.json().await?;
        
        // Map back entity_type from candidates
        let type_map: std::collections::HashMap<String, String> = candidates
            .iter()
            .map(|(id, _, t)| (id.clone(), t.clone()))
            .collect();
        
        Ok(result.results.into_iter().map(|r| {
            let entity_type = type_map.get(&r.id).cloned().unwrap_or_default();
            (r.id, r.text, entity_type, r.score as f32)
        }).collect())
    }
    
    /// Compute cosine similarity between two embeddings
    pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
        if a.len() != b.len() || a.is_empty() {
            return 0.0;
        }
        
        let dot: f64 = a.iter().zip(b.iter())
            .map(|(x, y)| (*x as f64) * (*y as f64))
            .sum();
        let norm_a: f64 = a.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt();
        let norm_b: f64 = b.iter().map(|x| (*x as f64).powi(2)).sum::<f64>().sqrt();
        
        if norm_a == 0.0 || norm_b == 0.0 {
            return 0.0;
        }
        
        dot / (norm_a * norm_b)
    }
}

impl Default for MLClient {
    fn default() -> Self {
        Self::new().expect("Failed to create ML client")
    }
}
