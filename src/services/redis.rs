//! Upstash Redis REST SDK
//! 
//! MVP Storage Architecture:
//! 
//! SEMANTIC KEY STRUCTURE:
//! - s:{session_id}:meta          → Session metadata (JSON)
//! - s:{session_id}:n:{node_id}   → Node data (JSON)
//! - s:{session_id}:e:{src}:{rel}:{dst} → Edge data (structured, interpretable)
//! - m:{user_id}:{memory_id}:graph → Persistent memory petagraph (no TTL)
//! - m:{user_id}:{memory_id}:meta  → Memory metadata
//! 
//! TTL POLICY:
//! - Session keys: 7-day inactivity TTL (refreshed on access)
//! - Memory keys: No TTL (permanent storage)
//! 
//! PETAGRAPH VISUALIZATION:
//! - Nodes: {id, label, type} - minimal metadata for D3
//! - Edges: {source, target, relation} - no weights/scores exposed

use anyhow::Result;
use serde::{Deserialize, Serialize};

// ============================================================================
// PETAGRAPH VISUALIZATION TYPES (D3 compatible, minimal metadata)
// ============================================================================

/// Node for D3 visualization - minimal metadata only
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PetagraphNode {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub node_type: String,  // "memory", "entity", "user"
}

/// Edge for D3 visualization - no internal details exposed
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PetagraphEdge {
    pub source: String,
    pub target: String,
    pub relation: String,
}

/// Complete Petagraph for frontend visualization
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PetagraphView {
    pub nodes: Vec<PetagraphNode>,
    pub edges: Vec<PetagraphEdge>,
    pub node_count: usize,
    pub edge_count: usize,
}

impl PetagraphView {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            node_count: 0,
            edge_count: 0,
        }
    }
    
    pub fn add_node(&mut self, id: String, label: String, node_type: String) {
        // Avoid duplicates
        if !self.nodes.iter().any(|n| n.id == id) {
            self.nodes.push(PetagraphNode { id, label, node_type });
            self.node_count = self.nodes.len();
        }
    }
    
    pub fn add_edge(&mut self, source: String, target: String, relation: String) {
        // Avoid duplicate edges
        if !self.edges.iter().any(|e| e.source == source && e.target == target && e.relation == relation) {
            self.edges.push(PetagraphEdge { source, target, relation });
            self.edge_count = self.edges.len();
        }
    }
}

impl Default for PetagraphView {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Default, Clone)]
pub struct SessionMeta {
    pub client_id: Option<String>,
    pub created_at: Option<String>,
}

/// Default inactivity TTL: 7 days (refreshed on access)
pub const DEFAULT_INACTIVITY_TTL: u64 = 7 * 24 * 60 * 60;

#[derive(Clone)]
pub struct RedisService {
    url: String,
    token: String,
    client: reqwest::Client,
    prefix: String,
}

#[derive(Debug, Deserialize)]
struct UpstashResponse<T> {
    result: Option<T>,
    error: Option<String>,
}

impl RedisService {
    pub fn new(url: &str, token: &str, prefix: &str) -> Result<Self> {
        Ok(Self {
            url: url.trim_end_matches('/').to_string(),
            token: token.to_string(),
            client: reqwest::Client::new(),
            prefix: prefix.to_string(),
        })
    }

    /// Execute a Redis command via REST
    async fn exec<T: for<'de> Deserialize<'de>>(&self, args: Vec<String>) -> Result<Option<T>> {
        let resp = self.client
            .post(&self.url)
            .header("Authorization", format!("Bearer {}", self.token))
            .json(&args)
            .send()
            .await?;

        if !resp.status().is_success() {
            let err = resp.text().await?;
            return Err(anyhow::anyhow!("Upstash error: {}", err));
        }

        let data: UpstashResponse<T> = resp.json().await?;
        if let Some(err) = data.error {
            return Err(anyhow::anyhow!("Upstash error: {}", err));
        }
        Ok(data.result)
    }

    // =========================================================================
    // SESSION STORAGE (ephemeral, 12hr inactivity TTL)
    // =========================================================================

    /// Get session graph - refreshes TTL on access (inactivity-based)
    pub async fn get_session(&self, session_id: &str, ttl_secs: u64) -> Result<Option<String>> {
        let key = format!("{}:session:{}", self.prefix, session_id);
        
        // GETEX refreshes TTL on read (inactivity-based expiry)
        let result: Option<String> = self.exec(vec![
            "GETEX".into(), 
            key, 
            "EX".into(), 
            ttl_secs.to_string()
        ]).await?;
        
        Ok(result)
    }

    /// Save session graph with inactivity TTL
    pub async fn set_session(&self, session_id: &str, graph_json: &str, ttl_secs: u64) -> Result<()> {
        let key = format!("{}:session:{}", self.prefix, session_id);
        let _: Option<String> = self.exec(vec![
            "SETEX".into(), 
            key, 
            ttl_secs.to_string(), 
            graph_json.to_string()
        ]).await?;
        Ok(())
    }

    /// Delete session explicitly
    pub async fn delete_session(&self, session_id: &str) -> Result<()> {
        let key = format!("{}:session:{}", self.prefix, session_id);
        let _: Option<i64> = self.exec(vec!["DEL".into(), key]).await?;
        Ok(())
    }
    
    // =========================================================================
    // PETAGRAPH SEMANTIC KEYS (MVP Architecture)
    // Key format: s:{session_id}:e:{src}:{rel}:{dst}
    // =========================================================================
    
    /// Store a node using semantic key: s:{session_id}:n:{node_id}
    pub async fn store_petagraph_node(
        &self,
        session_id: &str,
        node: &PetagraphNode,
        ttl_secs: u64,
    ) -> Result<()> {
        let key = format!("{}:s:{}:n:{}", self.prefix, session_id, node.id);
        let json = serde_json::to_string(node)?;
        let _: Option<String> = self.exec(vec![
            "SETEX".into(),
            key,
            ttl_secs.to_string(),
            json,
        ]).await?;
        
        // Also add to node index set for retrieval
        let index_key = format!("{}:s:{}:nodes", self.prefix, session_id);
        let _: Option<i64> = self.exec(vec![
            "SADD".into(),
            index_key.clone(),
            node.id.clone(),
        ]).await?;
        // Set TTL on index
        let _: Option<i64> = self.exec(vec![
            "EXPIRE".into(),
            index_key,
            ttl_secs.to_string(),
        ]).await?;
        
        Ok(())
    }
    
    /// Store an edge using semantic key: s:{session_id}:e:{src}:{rel}:{dst}
    pub async fn store_petagraph_edge(
        &self,
        session_id: &str,
        edge: &PetagraphEdge,
        ttl_secs: u64,
    ) -> Result<()> {
        // Semantic key format: s:{session_id}:e:{src}:{rel}:{dst}
        let key = format!(
            "{}:s:{}:e:{}:{}:{}",
            self.prefix,
            session_id,
            edge.source,
            edge.relation,
            edge.target
        );
        let json = serde_json::to_string(edge)?;
        let _: Option<String> = self.exec(vec![
            "SETEX".into(),
            key.clone(),
            ttl_secs.to_string(),
            json,
        ]).await?;
        
        // Add to edge index set for retrieval
        let index_key = format!("{}:s:{}:edges", self.prefix, session_id);
        let _: Option<i64> = self.exec(vec![
            "SADD".into(),
            index_key.clone(),
            key,
        ]).await?;
        // Set TTL on index
        let _: Option<i64> = self.exec(vec![
            "EXPIRE".into(),
            index_key,
            ttl_secs.to_string(),
        ]).await?;
        
        Ok(())
    }
    
    /// Get all nodes for a session (for D3 visualization)
    pub async fn get_petagraph_nodes(&self, session_id: &str, ttl_secs: u64) -> Result<Vec<PetagraphNode>> {
        // Get node IDs from index
        let index_key = format!("{}:s:{}:nodes", self.prefix, session_id);
        let node_ids: Option<Vec<String>> = self.exec(vec![
            "SMEMBERS".into(),
            index_key,
        ]).await?;
        
        let mut nodes = Vec::new();
        if let Some(ids) = node_ids {
            for node_id in ids {
                let key = format!("{}:s:{}:n:{}", self.prefix, session_id, node_id);
                // Refresh TTL on access
                if let Some(json) = self.exec::<String>(vec![
                    "GETEX".into(),
                    key,
                    "EX".into(),
                    ttl_secs.to_string(),
                ]).await? {
                    if let Ok(node) = serde_json::from_str(&json) {
                        nodes.push(node);
                    }
                }
            }
        }
        Ok(nodes)
    }
    
    /// Get all edges for a session (for D3 visualization)
    pub async fn get_petagraph_edges(&self, session_id: &str, ttl_secs: u64) -> Result<Vec<PetagraphEdge>> {
        // Get edge keys from index
        let index_key = format!("{}:s:{}:edges", self.prefix, session_id);
        let edge_keys: Option<Vec<String>> = self.exec(vec![
            "SMEMBERS".into(),
            index_key,
        ]).await?;
        
        let mut edges = Vec::new();
        if let Some(keys) = edge_keys {
            for key in keys {
                // Refresh TTL on access
                if let Some(json) = self.exec::<String>(vec![
                    "GETEX".into(),
                    key,
                    "EX".into(),
                    ttl_secs.to_string(),
                ]).await? {
                    if let Ok(edge) = serde_json::from_str(&json) {
                        edges.push(edge);
                    }
                }
            }
        }
        Ok(edges)
    }
    
    /// Get complete Petagraph view for frontend visualization
    pub async fn get_petagraph_view(&self, session_id: &str, ttl_secs: u64) -> Result<PetagraphView> {
        let nodes = self.get_petagraph_nodes(session_id, ttl_secs).await?;
        let edges = self.get_petagraph_edges(session_id, ttl_secs).await?;
        
        Ok(PetagraphView {
            node_count: nodes.len(),
            edge_count: edges.len(),
            nodes,
            edges,
        })
    }
    
    // =========================================================================
    // MEMORY PETAGRAPH (persistent, no TTL)
    // Key format: m:{user_id}:{memory_id}:*
    // =========================================================================
    
    /// Store memory petagraph (persistent, no TTL)
    pub async fn store_memory_petagraph(
        &self,
        user_id: &str,
        memory_id: &str,
        petagraph: &PetagraphView,
    ) -> Result<()> {
        let key = format!("{}:m:{}:{}:graph", self.prefix, user_id, memory_id);
        let json = serde_json::to_string(petagraph)?;
        let _: Option<String> = self.exec(vec![
            "SET".into(),
            key,
            json,
        ]).await?;
        Ok(())
    }
    
    /// Get memory petagraph (persistent)
    pub async fn get_memory_petagraph(
        &self,
        user_id: &str,
        memory_id: &str,
    ) -> Result<Option<PetagraphView>> {
        let key = format!("{}:m:{}:{}:graph", self.prefix, user_id, memory_id);
        let result: Option<String> = self.exec(vec!["GET".into(), key]).await?;
        
        match result {
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => Ok(None),
        }
    }
    
    /// Add node to memory petagraph
    pub async fn add_memory_node(
        &self,
        user_id: &str,
        memory_id: &str,
        node: &PetagraphNode,
    ) -> Result<()> {
        // Get current petagraph or create new
        let mut petagraph = self.get_memory_petagraph(user_id, memory_id)
            .await?
            .unwrap_or_default();
        
        petagraph.add_node(node.id.clone(), node.label.clone(), node.node_type.clone());
        self.store_memory_petagraph(user_id, memory_id, &petagraph).await
    }
    
    /// Add edge to memory petagraph
    pub async fn add_memory_edge(
        &self,
        user_id: &str,
        memory_id: &str,
        edge: &PetagraphEdge,
    ) -> Result<()> {
        // Get current petagraph or create new
        let mut petagraph = self.get_memory_petagraph(user_id, memory_id)
            .await?
            .unwrap_or_default();
        
        petagraph.add_edge(edge.source.clone(), edge.target.clone(), edge.relation.clone());
        self.store_memory_petagraph(user_id, memory_id, &petagraph).await
    }

    // =========================================================================
    // LEGACY COMPAT (maps to new structure)
    // =========================================================================

    /// Legacy: Get graph (maps to session)
    pub async fn get_graph(&self, session_id: &str) -> Result<Option<String>> {
        self.get_session(session_id, DEFAULT_INACTIVITY_TTL).await
    }

    /// Legacy: Set graph (maps to session with default TTL)
    pub async fn set_graph(&self, session_id: &str, graph_json: &str, ttl_secs: u64) -> Result<()> {
        self.set_session(session_id, graph_json, ttl_secs).await
    }

    /// Ping test
    pub async fn ping(&self) -> Result<bool> {
        let result: Option<String> = self.exec(vec!["PING".into()]).await?;
        Ok(result == Some("PONG".to_string()))
    }

    // =========================================================================
    // SESSION INDEX (for listing sessions)
    // =========================================================================

    pub async fn index_session(&self, session_id: &str) -> Result<()> {
        let key = format!("{}:sessions", self.prefix);
        let _: Option<i64> = self.exec(vec!["SADD".into(), key, session_id.to_string()]).await?;
        Ok(())
    }

    pub async fn list_sessions(&self) -> Result<Vec<String>> {
        let key = format!("{}:sessions", self.prefix);
        let result: Option<Vec<String>> = self.exec(vec!["SMEMBERS".into(), key]).await?;
        Ok(result.unwrap_or_default())
    }

    pub async fn session_exists(&self, session_id: &str) -> Result<bool> {
        let key = format!("{}:session:{}", self.prefix, session_id);
        let result: Option<i64> = self.exec(vec!["EXISTS".into(), key]).await?;
        Ok(result.unwrap_or(0) == 1)
    }

    pub async fn set_session_meta(
        &self,
        session_id: &str,
        client_id: &str,
        created_at: &str,
        ttl_secs: u64,
    ) -> Result<()> {
        let key = format!("{}:session_meta:{}", self.prefix, session_id);
        let _: Option<i64> = self.exec(vec![
            "HSET".into(),
            key.clone(),
            "client_id".into(),
            client_id.to_string(),
            "created_at".into(),
            created_at.to_string(),
        ])
        .await?;

        let _: Option<i64> = self.exec(vec![
            "EXPIRE".into(),
            key,
            ttl_secs.to_string(),
        ])
        .await?;

        Ok(())
    }

    pub async fn get_session_meta(&self, session_id: &str) -> Result<SessionMeta> {
        let key = format!("{}:session_meta:{}", self.prefix, session_id);
        let result: Option<Vec<String>> = self.exec(vec!["HGETALL".into(), key]).await?;
        let values = result.unwrap_or_default();

        // Upstash returns [k1, v1, k2, v2, ...]
        let mut meta = SessionMeta::default();
        let mut it = values.into_iter();
        while let (Some(k), Some(v)) = (it.next(), it.next()) {
            match k.as_str() {
                "client_id" => meta.client_id = Some(v),
                "created_at" => meta.created_at = Some(v),
                _ => {}
            }
        }

        Ok(meta)
    }

    // ===== MVP GRAPH STORAGE METHODS =====

    /// Store an empty graph for a new memory
    pub async fn store_empty_graph(&self, key: &str) -> Result<()> {
        let graph_json = serde_json::json!({
            "nodes": [],
            "edges": []
        }).to_string();
        
        // Use set_session which handles the prefixing (1 year TTL for "permanent" storage)
        let session_key = key.strip_prefix("memory:").and_then(|k| k.strip_suffix(":graph")).unwrap_or(key);
        self.set_session(session_key, &graph_json, 31536000).await?;  // 1 year in seconds
        Ok(())
    }

    /// Get a memory graph from storage (for memory visualization)
    /// Returns JSON that can be parsed into GraphData
    pub async fn get_memory_graph(&self, key: &str) -> Result<Option<String>> {
        let session_key = key.strip_prefix("memory:").and_then(|k| k.strip_suffix(":graph")).unwrap_or(key);
        self.get_session(session_key, 31536000).await  // 1 year in seconds
    }

    /// Store a memory graph in Redis
    pub async fn store_memory_graph(&self, key: &str, graph_json: &str) -> Result<()> {
        let session_key = key.strip_prefix("memory:").and_then(|k| k.strip_suffix(":graph")).unwrap_or(key);
        self.set_session(session_key, graph_json, 31536000).await?;  // 1 year in seconds
        Ok(())
    }
}
