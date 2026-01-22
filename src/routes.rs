//! API Routes - Engram Memory Infrastructure
//!
//! Open Source Edition
//! Copyright 2024 Aniate Labs (Kabir Murjani)
//! Licensed under the Apache License, Version 2.0
//!
//! ============================================================================
//! MEMORY vs SESSION MODEL
//! ============================================================================
//!
//! - **Memory** = Persistent storage (survives restarts)
//!   - Store knowledge via `/memory/{name}/store`
//!   - Query knowledge via `/memory/{name}/query`
//!
//! - **Session** = Ephemeral conversation context
//!   - Can optionally load from a Memory
//!   - Builds knowledge graph during conversation
//!   - Expires after TTL (default: 7 days)

use axum::{
    extract::{State, Path},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::services::AppState;

// ============================================================================
// TYPES
// ============================================================================

#[derive(Debug, Serialize)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
    pub ml_service: bool,
    pub redis: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateMemoryRequest {
    pub memory_name: String,
}

#[derive(Debug, Serialize)]
pub struct CreateMemoryResponse {
    pub memory_uid: String,
    pub memory_name: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct MemoryMetadata {
    pub memory_uid: String,
    pub memory_name: String,
    pub nodes_count: i32,
    pub edges_count: i32,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct ListMemoriesResponse {
    pub memories: Vec<MemoryMetadata>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSessionRequest {
    #[serde(default)]
    pub memory_name: Option<String>,
    #[serde(default)]
    pub session_name: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateSessionResponse {
    pub session_uid: String,
    pub session_name: String,
    pub base_memory: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct SessionMetadata {
    pub session_uid: String,
    pub session_name: String,
    pub base_memory: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct ListSessionsResponse {
    pub sessions: Vec<SessionMetadata>,
}

#[derive(Debug, Deserialize)]
pub struct StoreRequest {
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct IngestRequest {
    #[serde(default)]
    pub entities: Vec<IngestEntity>,
    #[serde(default)]
    pub facts: Vec<IngestFact>,
}

#[derive(Debug, Deserialize)]
pub struct IngestEntity {
    pub name: String,
    #[serde(rename = "type")]
    pub entity_type: String,
}

#[derive(Debug, Deserialize)]
pub struct IngestFact {
    pub subject: String,
    pub predicate: String,
    pub object: String,
}

#[derive(Debug, Serialize)]
pub struct StoreResponse {
    pub nodes_added: i32,
    pub edges_added: i32,
    pub graph: GraphData,
}

#[derive(Debug, Deserialize)]
pub struct QueryRequest {
    pub text: String,
    #[serde(default = "default_top_k")]
    pub top_k: usize,
}

fn default_top_k() -> usize { 5 }

#[derive(Debug, Serialize)]
pub struct QueryResponse {
    pub results: Vec<SearchResult>,
    pub graph: GraphData,
}

#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub id: String,
    pub text: String,
    pub entity_type: String,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphNode {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub node_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub source: String,
    pub target: String,
    pub label: String,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct GraphData {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl ApiError {
    pub fn bad_request(message: &str) -> (StatusCode, Json<Self>) {
        (StatusCode::BAD_REQUEST, Json(Self {
            error: "bad_request".to_string(),
            message: Some(message.to_string()),
        }))
    }

    pub fn not_found(message: &str) -> (StatusCode, Json<Self>) {
        (StatusCode::NOT_FOUND, Json(Self {
            error: "not_found".to_string(),
            message: Some(message.to_string()),
        }))
    }

    pub fn internal(message: &str) -> (StatusCode, Json<Self>) {
        (StatusCode::INTERNAL_SERVER_ERROR, Json(Self {
            error: "internal_error".to_string(),
            message: Some(message.to_string()),
        }))
    }
}

// ============================================================================
// HEALTH
// ============================================================================

pub async fn health(
    State(state): State<Arc<AppState>>,
) -> Json<HealthResponse> {
    let ml_service = state.ml.is_some();
    let redis = state.redis.is_some();
    
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        ml_service,
        redis,
    })
}

// ============================================================================
// MEMORY ENDPOINTS
// ============================================================================

pub async fn create_memory(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateMemoryRequest>,
) -> Result<(StatusCode, Json<CreateMemoryResponse>), (StatusCode, Json<ApiError>)> {
    let memory_name = req.memory_name.trim();
    if memory_name.is_empty() {
        return Err(ApiError::bad_request("memory_name cannot be empty"));
    }

    let memory_uid = format!("mem_{}", uuid::Uuid::new_v4());
    let created_at = chrono::Utc::now().to_rfc3339();

    // Initialize empty graph in Redis if available
    if let Some(ref redis) = state.redis {
        let graph_key = format!("memory:{}:graph", memory_uid);
        let _ = redis.store_empty_graph(&graph_key).await;
        
        // Store memory metadata
        let metadata_key = format!("memory:{}:metadata", memory_uid);
        let metadata = serde_json::json!({
            "memory_uid": memory_uid,
            "memory_name": memory_name,
            "created_at": created_at
        });
        let _ = redis.set_json(&metadata_key, &metadata.to_string(), 0).await;
    }

    Ok((StatusCode::CREATED, Json(CreateMemoryResponse {
        memory_uid,
        memory_name: memory_name.to_string(),
        created_at,
    })))
}

pub async fn list_memories(
    State(state): State<Arc<AppState>>,
) -> Json<ListMemoriesResponse> {
    // In open source version, memories are listed from Redis keys
    // For now, return empty list - full implementation would scan Redis
    let memories = if let Some(ref redis) = state.redis {
        match redis.scan_keys("memory:*:metadata").await {
            Ok(keys) => {
                let mut mems = Vec::new();
                for key in keys {
                    if let Ok(Some(json_str)) = redis.get_json(&key).await {
                        if let Ok(meta) = serde_json::from_str::<serde_json::Value>(&json_str) {
                            mems.push(MemoryMetadata {
                                memory_uid: meta["memory_uid"].as_str().unwrap_or("").to_string(),
                                memory_name: meta["memory_name"].as_str().unwrap_or("").to_string(),
                                nodes_count: 0,
                                edges_count: 0,
                                created_at: meta["created_at"].as_str().unwrap_or("").to_string(),
                            });
                        }
                    }
                }
                mems
            }
            Err(_) => vec![],
        }
    } else {
        vec![]
    };

    Json(ListMemoriesResponse { memories })
}

pub async fn store_to_memory(
    State(state): State<Arc<AppState>>,
    Path(memory_name): Path<String>,
    Json(req): Json<StoreRequest>,
) -> Result<Json<StoreResponse>, (StatusCode, Json<ApiError>)> {
    let text = req.text.trim();
    if text.is_empty() {
        return Err(ApiError::bad_request("text cannot be empty"));
    }

    let memory_uid = format!("mem_{}", memory_name);
    let graph_key = format!("memory:{}:graph", memory_uid);

    // Get existing graph
    let mut graph = if let Some(ref redis) = state.redis {
        match redis.get_memory_graph(&graph_key).await {
            Ok(Some(json_str)) => {
                serde_json::from_str::<GraphData>(&json_str).unwrap_or_default()
            }
            _ => GraphData::default(),
        }
    } else {
        GraphData::default()
    };

    // Extract entities using ML service
    let mut nodes_added = 0;
    let mut edges_added = 0;

    if let Some(ref ml) = state.ml {
        match ml.extract_entities(text).await {
            Ok(entities) => {
                for ent in entities {
                    let node_id = ent.text.to_lowercase().replace(' ', "_");
                    if !graph.nodes.iter().any(|n| n.id == node_id) {
                        graph.nodes.push(GraphNode {
                            id: node_id.clone(),
                            label: ent.text.clone(),
                            node_type: ent.entity_type.clone(),
                            embedding: None,
                        });
                        nodes_added += 1;
                    }
                }
            }
            Err(e) => {
                tracing::warn!("ML extraction failed: {}, using regex fallback", e);
            }
        }
    }

    // Save updated graph
    if let Some(ref redis) = state.redis {
        let graph_json = serde_json::to_string(&graph).unwrap_or_default();
        let _ = redis.set_json(&graph_key, &graph_json, 0).await;
    }

    Ok(Json(StoreResponse {
        nodes_added,
        edges_added,
        graph,
    }))
}

pub async fn query_memory(
    State(state): State<Arc<AppState>>,
    Path(memory_name): Path<String>,
    Json(req): Json<QueryRequest>,
) -> Result<Json<QueryResponse>, (StatusCode, Json<ApiError>)> {
    let text = req.text.trim();
    if text.is_empty() {
        return Err(ApiError::bad_request("text cannot be empty"));
    }

    let memory_uid = format!("mem_{}", memory_name);
    let graph_key = format!("memory:{}:graph", memory_uid);

    // Get graph
    let graph = if let Some(ref redis) = state.redis {
        match redis.get_memory_graph(&graph_key).await {
            Ok(Some(json_str)) => {
                serde_json::from_str::<GraphData>(&json_str).unwrap_or_default()
            }
            _ => GraphData::default(),
        }
    } else {
        GraphData::default()
    };

    // Semantic search
    let results = if let Some(ref ml) = state.ml {
        let candidates: Vec<(String, String, String)> = graph.nodes.iter()
            .map(|n| (n.id.clone(), n.label.clone(), n.node_type.clone()))
            .collect();

        if candidates.is_empty() {
            vec![]
        } else {
            match ml.semantic_search(text, &candidates, req.top_k).await {
                Ok(search_results) => search_results.into_iter()
                    .map(|(id, label, entity_type, score)| SearchResult {
                        id, text: label, entity_type, score,
                    })
                    .collect(),
                Err(_) => candidates.into_iter().take(req.top_k)
                    .map(|(id, label, t)| SearchResult {
                        id, text: label, entity_type: t, score: 0.0,
                    })
                    .collect(),
            }
        }
    } else {
        graph.nodes.iter().take(req.top_k)
            .map(|n| SearchResult {
                id: n.id.clone(),
                text: n.label.clone(),
                entity_type: n.node_type.clone(),
                score: 0.0,
            })
            .collect()
    };

    Ok(Json(QueryResponse { results, graph }))
}

pub async fn get_memory_graph(
    State(state): State<Arc<AppState>>,
    Path(memory_name): Path<String>,
) -> Result<Json<GraphData>, (StatusCode, Json<ApiError>)> {
    let memory_uid = format!("mem_{}", memory_name);
    let graph_key = format!("memory:{}:graph", memory_uid);

    let graph = if let Some(ref redis) = state.redis {
        match redis.get_memory_graph(&graph_key).await {
            Ok(Some(json_str)) => {
                serde_json::from_str::<GraphData>(&json_str).unwrap_or_default()
            }
            _ => GraphData::default(),
        }
    } else {
        GraphData::default()
    };

    Ok(Json(graph))
}

// ============================================================================
// SESSION ENDPOINTS
// ============================================================================

pub async fn create_session(
    State(state): State<Arc<AppState>>,
    Json(req): Json<CreateSessionRequest>,
) -> Result<(StatusCode, Json<CreateSessionResponse>), (StatusCode, Json<ApiError>)> {
    let session_uid = format!("sess_{}", uuid::Uuid::new_v4());
    let session_name = req.session_name.unwrap_or_else(|| session_uid.clone());
    let created_at = chrono::Utc::now().to_rfc3339();

    // Create session
    let session = state.get_session(&session_uid).await
        .map_err(|e| ApiError::internal(&e.to_string()))?;

    // If memory_name provided, load from memory
    if let Some(ref memory_name) = req.memory_name {
        let memory_uid = format!("mem_{}", memory_name);
        let graph_key = format!("memory:{}:graph", memory_uid);

        if let Some(ref redis) = state.redis {
            if let Ok(Some(json_str)) = redis.get_memory_graph(&graph_key).await {
                let mut sess = session;
                sess.load_from_json(&json_str);
                state.save_session(&session_uid, &sess).await
                    .map_err(|e| ApiError::internal(&e.to_string()))?;
            }
        }
    }

    Ok((StatusCode::CREATED, Json(CreateSessionResponse {
        session_uid,
        session_name,
        base_memory: req.memory_name,
        created_at,
    })))
}

pub async fn list_sessions(
    State(_state): State<Arc<AppState>>,
) -> Json<ListSessionsResponse> {
    // In open source version, sessions would be listed from Redis
    Json(ListSessionsResponse { sessions: vec![] })
}

pub async fn ingest_to_session(
    State(state): State<Arc<AppState>>,
    Path(session_uid): Path<String>,
    Json(req): Json<IngestRequest>,
) -> Result<Json<StoreResponse>, (StatusCode, Json<ApiError>)> {
    let mut session = state.get_session(&session_uid).await
        .map_err(|e| ApiError::internal(&e.to_string()))?;

    let mut nodes_added = 0;
    let mut edges_added = 0;

    // Add entities
    for ent in req.entities {
        let node_id = ent.name.to_lowercase().replace(' ', "_");
        session.add_entity(&node_id, &ent.name, &ent.entity_type);
        nodes_added += 1;
    }

    // Add facts as edges
    for fact in req.facts {
        let subject_id = fact.subject.to_lowercase().replace(' ', "_");
        let object_id = fact.object.to_lowercase().replace(' ', "_");
        session.add_relationship(&subject_id, &object_id, &fact.predicate);
        edges_added += 1;
    }

    // Save session
    state.save_session(&session_uid, &session).await
        .map_err(|e| ApiError::internal(&e.to_string()))?;

    // Build graph response
    let graph_json = session.to_json();
    let graph: GraphData = serde_json::from_str(&graph_json).unwrap_or_default();

    Ok(Json(StoreResponse {
        nodes_added,
        edges_added,
        graph,
    }))
}

pub async fn query_session(
    State(state): State<Arc<AppState>>,
    Path(session_uid): Path<String>,
    Json(req): Json<QueryRequest>,
) -> Result<Json<QueryResponse>, (StatusCode, Json<ApiError>)> {
    let text = req.text.trim();
    if text.is_empty() {
        return Err(ApiError::bad_request("text cannot be empty"));
    }

    let session = state.get_session(&session_uid).await
        .map_err(|e| ApiError::internal(&e.to_string()))?;

    let graph_json = session.to_json();
    let graph: GraphData = serde_json::from_str(&graph_json).unwrap_or_default();

    // Semantic search
    let results = if let Some(ref ml) = state.ml {
        let candidates: Vec<(String, String, String)> = graph.nodes.iter()
            .map(|n| (n.id.clone(), n.label.clone(), n.node_type.clone()))
            .collect();

        if candidates.is_empty() {
            vec![]
        } else {
            match ml.semantic_search(text, &candidates, req.top_k).await {
                Ok(search_results) => search_results.into_iter()
                    .map(|(id, label, entity_type, score)| SearchResult {
                        id, text: label, entity_type, score,
                    })
                    .collect(),
                Err(_) => candidates.into_iter().take(req.top_k)
                    .map(|(id, label, t)| SearchResult {
                        id, text: label, entity_type: t, score: 0.0,
                    })
                    .collect(),
            }
        }
    } else {
        graph.nodes.iter().take(req.top_k)
            .map(|n| SearchResult {
                id: n.id.clone(),
                text: n.label.clone(),
                entity_type: n.node_type.clone(),
                score: 0.0,
            })
            .collect()
    };

    Ok(Json(QueryResponse { results, graph }))
}

pub async fn get_session_graph(
    State(state): State<Arc<AppState>>,
    Path(session_uid): Path<String>,
) -> Result<Json<GraphData>, (StatusCode, Json<ApiError>)> {
    let session = state.get_session(&session_uid).await
        .map_err(|e| ApiError::internal(&e.to_string()))?;

    let graph_json = session.to_json();
    let graph: GraphData = serde_json::from_str(&graph_json).unwrap_or_default();

    Ok(Json(graph))
}
