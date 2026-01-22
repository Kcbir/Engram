//! High-performance graph data structure using petgraph
//!
//! Uses adjacency list representation optimized for:
//! - Fast neighbor lookup: O(1) amortized
//! - Efficient k-hop traversal: O(k * avg_degree)
//! - Memory-efficient storage with interned strings

use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::EdgeRef;
use petgraph::Direction;
use rustc_hash::FxHashMap;
use smallvec::SmallVec;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::Instant;

// ============================================================================
// Internal Node/Edge Types
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InternalNode {
    pub id: String,
    pub label: String,
    pub node_type: String,
    pub weight: f64,
    pub page_rank: f64,
    pub degree: u32,
    pub last_accessed: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InternalEdge {
    pub label: String,
    pub weight: f64,
    pub edge_type: String,
}

// ============================================================================
// Session Handle (WASM-exposed graph manager)
// ============================================================================

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct SessionHandle {
    session_id: String,
    graph: DiGraph<InternalNode, InternalEdge>,
    id_to_index: FxHashMap<String, NodeIndex>,
    max_nodes: usize,
    access_counter: u64,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl SessionHandle {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(session_id: &str, max_nodes: usize) -> Self {
        Self {
            session_id: session_id.to_string(),
            graph: DiGraph::with_capacity(max_nodes, max_nodes * 4),
            id_to_index: FxHashMap::default(),
            max_nodes,
            access_counter: 0,
        }
    }

    /// Add a node to the graph
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn add_node(&mut self, id: &str, label: &str, node_type: &str, weight: f64) -> bool {
        if self.id_to_index.contains_key(id) {
            return false; // Already exists
        }
        
        if self.graph.node_count() >= self.max_nodes {
            self.evict_lru_nodes(self.max_nodes / 10); // Evict 10%
        }

        self.access_counter += 1;
        let node = InternalNode {
            id: id.to_string(),
            label: label.to_string(),
            node_type: node_type.to_string(),
            weight,
            page_rank: 0.0,
            degree: 0,
            last_accessed: self.access_counter,
        };

        let idx = self.graph.add_node(node);
        self.id_to_index.insert(id.to_string(), idx);
        true
    }

    /// Add an edge between two nodes
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn add_edge(&mut self, source: &str, target: &str, label: &str, weight: f64) -> bool {
        let source_idx = match self.id_to_index.get(source) {
            Some(&idx) => idx,
            None => return false,
        };
        let target_idx = match self.id_to_index.get(target) {
            Some(&idx) => idx,
            None => return false,
        };

        let edge = InternalEdge {
            label: label.to_string(),
            weight,
            edge_type: label.to_string(),
        };

        self.graph.add_edge(source_idx, target_idx, edge);
        
        // Update degrees
        if let Some(node) = self.graph.node_weight_mut(source_idx) {
            node.degree += 1;
        }
        if let Some(node) = self.graph.node_weight_mut(target_idx) {
            node.degree += 1;
        }

        true
    }

    /// Check if node exists
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn has_node(&self, id: &str) -> bool {
        self.id_to_index.contains_key(id)
    }

    /// Get node count
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn node_count(&self) -> usize {
        self.graph.node_count()
    }

    /// Get edge count
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn edge_count(&self) -> usize {
        self.graph.edge_count()
    }

    /// Get k-hop subgraph as JSON (hot path - must be fast)
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn get_k_hop_subgraph(&mut self, center_ids_json: &str, k: usize, max_nodes: usize, min_weight: f64) -> String {
        let start = Instant::now();
        
        let center_ids: Vec<String> = serde_json::from_str(center_ids_json).unwrap_or_default();
        let mut visited: FxHashMap<NodeIndex, u32> = FxHashMap::default();
        let mut result_node_indices: Vec<NodeIndex> = Vec::with_capacity(max_nodes);
        let mut result_edges: Vec<(String, String, String, f64)> = Vec::new();
        
        // BFS from center nodes
        let mut queue: SmallVec<[(NodeIndex, u32); 64]> = SmallVec::new();
        
        for id in &center_ids {
            if let Some(&idx) = self.id_to_index.get(id) {
                queue.push((idx, 0));
                visited.insert(idx, 0);
            }
        }

        while let Some((node_idx, depth)) = queue.pop() {
            if result_node_indices.len() >= max_nodes {
                break;
            }

            result_node_indices.push(node_idx);

            if depth < k as u32 {
                // Explore outgoing edges
                for edge_ref in self.graph.edges_directed(node_idx, Direction::Outgoing) {
                    let edge = edge_ref.weight();
                    if edge.weight >= min_weight {
                        let target = edge_ref.target();
                        if !visited.contains_key(&target) {
                            visited.insert(target, depth + 1);
                            queue.push((target, depth + 1));
                            
                            if let (Some(src), Some(tgt)) = (
                                self.graph.node_weight(node_idx),
                                self.graph.node_weight(target)
                            ) {
                                result_edges.push((src.id.clone(), tgt.id.clone(), edge.label.clone(), edge.weight));
                            }
                        }
                    }
                }

                // Explore incoming edges
                for edge_ref in self.graph.edges_directed(node_idx, Direction::Incoming) {
                    let edge = edge_ref.weight();
                    if edge.weight >= min_weight {
                        let source = edge_ref.source();
                        if !visited.contains_key(&source) {
                            visited.insert(source, depth + 1);
                            queue.push((source, depth + 1));
                            
                            if let (Some(src), Some(tgt)) = (
                                self.graph.node_weight(source),
                                self.graph.node_weight(node_idx)
                            ) {
                                result_edges.push((src.id.clone(), tgt.id.clone(), edge.label.clone(), edge.weight));
                            }
                        }
                    }
                }
            }
        }

        // Update access times - collect indices first to avoid borrow issues
        let indices_to_update: Vec<_> = visited.keys().copied().collect();
        self.access_counter += 1;
        for idx in indices_to_update {
            if let Some(node) = self.graph.node_weight_mut(idx) {
                node.last_accessed = self.access_counter;
            }
        }

        // Collect result nodes
        let result_nodes: Vec<_> = result_node_indices.iter()
            .filter_map(|&idx| self.graph.node_weight(idx))
            .collect();

        let elapsed = start.elapsed().as_micros() as u64;

        // Serialize result
        let result = serde_json::json!({
            "nodes": result_nodes,
            "edges": result_edges.iter().map(|(s, t, label, weight)| {
                serde_json::json!({
                    "source": s,
                    "target": t,
                    "label": label,
                    "weight": weight
                })
            }).collect::<Vec<_>>(),
            "latency_us": elapsed,
            "node_count": result_nodes.len(),
            "edge_count": result_edges.len()
        });

        serde_json::to_string(&result).unwrap_or_default()
    }

    /// Find shortest path between two nodes (Dijkstra)
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn shortest_path(&self, source: &str, target: &str, max_depth: usize) -> String {
        let start = Instant::now();
        
        let source_idx = match self.id_to_index.get(source) {
            Some(&idx) => idx,
            None => return "null".to_string(),
        };
        let target_idx = match self.id_to_index.get(target) {
            Some(&idx) => idx,
            None => return "null".to_string(),
        };

        // Simple BFS for now (can upgrade to Dijkstra with weights)
        let mut visited: FxHashMap<NodeIndex, (NodeIndex, f64)> = FxHashMap::default();
        let mut queue: SmallVec<[(NodeIndex, f64, u32); 128]> = SmallVec::new();
        
        queue.push((source_idx, 0.0, 0));
        visited.insert(source_idx, (source_idx, 0.0));

        while let Some((current, dist, depth)) = queue.pop() {
            if current == target_idx {
                break;
            }
            
            if depth as usize >= max_depth {
                continue;
            }

            for edge_ref in self.graph.edges_directed(current, Direction::Outgoing) {
                let next = edge_ref.target();
                let edge_weight = 1.0 - edge_ref.weight().weight; // Lower is better
                let new_dist = dist + edge_weight;
                
                if !visited.contains_key(&next) || visited[&next].1 > new_dist {
                    visited.insert(next, (current, new_dist));
                    queue.push((next, new_dist, depth + 1));
                }
            }
        }

        // Reconstruct path
        if !visited.contains_key(&target_idx) {
            return "null".to_string();
        }

        let mut path: Vec<String> = Vec::new();
        let mut current = target_idx;
        
        while current != source_idx {
            if let Some(node) = self.graph.node_weight(current) {
                path.push(node.id.clone());
            }
            current = visited[&current].0;
        }
        if let Some(node) = self.graph.node_weight(source_idx) {
            path.push(node.id.clone());
        }
        path.reverse();

        let elapsed = start.elapsed().as_micros() as u64;
        let score = if visited.contains_key(&target_idx) {
            1.0 - visited[&target_idx].1 / (path.len() as f64)
        } else {
            0.0
        };

        serde_json::json!({
            "nodes": path,
            "score": score,
            "length": path.len(),
            "latency_us": elapsed
        }).to_string()
    }

    /// Compute PageRank (simplified power iteration)
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn compute_pagerank(&mut self, iterations: usize, damping: f64) {
        let n = self.graph.node_count();
        if n == 0 {
            return;
        }

        let n_f64 = n as f64;
        
        // Initialize
        for idx in self.graph.node_indices() {
            if let Some(node) = self.graph.node_weight_mut(idx) {
                node.page_rank = 1.0 / n_f64;
            }
        }

        // Power iteration
        for _ in 0..iterations {
            let mut new_ranks: FxHashMap<NodeIndex, f64> = FxHashMap::default();
            
            for idx in self.graph.node_indices() {
                let mut rank = (1.0 - damping) / n_f64;
                
                // Sum contributions from incoming edges
                for edge_ref in self.graph.edges_directed(idx, Direction::Incoming) {
                    let source = edge_ref.source();
                    if let Some(source_node) = self.graph.node_weight(source) {
                        if source_node.degree > 0 {
                            rank += damping * (source_node.page_rank / source_node.degree as f64);
                        }
                    }
                }
                
                new_ranks.insert(idx, rank);
            }

            // Update ranks
            for (idx, rank) in new_ranks {
                if let Some(node) = self.graph.node_weight_mut(idx) {
                    node.page_rank = rank;
                }
            }
        }
    }

    /// Get graph stats as JSON
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn get_stats(&self) -> String {
        let mut total_degree: u32 = 0;
        let mut max_degree: u32 = 0;
        
        for idx in self.graph.node_indices() {
            if let Some(node) = self.graph.node_weight(idx) {
                total_degree += node.degree;
                if node.degree > max_degree {
                    max_degree = node.degree;
                }
            }
        }

        let node_count = self.graph.node_count();
        let avg_degree = if node_count > 0 {
            total_degree as f64 / node_count as f64
        } else {
            0.0
        };

        serde_json::json!({
            "session_id": self.session_id,
            "node_count": node_count,
            "edge_count": self.graph.edge_count(),
            "avg_degree": avg_degree,
            "max_degree": max_degree,
            "max_nodes": self.max_nodes
        }).to_string()
    }

    /// Clear the graph
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn clear(&mut self) {
        self.graph.clear();
        self.id_to_index.clear();
    }

    /// Evict least recently used nodes
    fn evict_lru_nodes(&mut self, count: usize) {
        let mut nodes_by_access: Vec<(NodeIndex, u64)> = self.graph
            .node_indices()
            .filter_map(|idx| {
                self.graph.node_weight(idx).map(|n| (idx, n.last_accessed))
            })
            .collect();
        
        nodes_by_access.sort_by_key(|(_, access)| *access);
        
        for (idx, _) in nodes_by_access.into_iter().take(count) {
            if let Some(node) = self.graph.node_weight(idx) {
                self.id_to_index.remove(&node.id);
            }
            self.graph.remove_node(idx);
        }
    }

    /// Load graph from JSON
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn load_from_json(&mut self, json: &str) -> bool {
        #[derive(Deserialize)]
        struct GraphJson {
            nodes: Vec<NodeJson>,
            edges: Vec<EdgeJson>,
        }
        #[derive(Deserialize)]
        struct NodeJson {
            id: String,
            label: String,
            #[serde(rename = "type", default)]
            node_type: Option<String>,
        }
        #[derive(Deserialize)]
        struct EdgeJson {
            source: String,
            target: String,
            #[serde(default)]
            label: Option<String>,
            #[serde(default = "default_weight")]
            weight: f64,
        }
        fn default_weight() -> f64 { 0.5 }

        let data: GraphJson = match serde_json::from_str(json) {
            Ok(d) => d,
            Err(_) => return false,
        };

        for node in data.nodes {
            self.add_node(
                &node.id,
                &node.label,
                node.node_type.as_deref().unwrap_or("OTH"),
                1.0
            );
        }

        for edge in data.edges {
            self.add_edge(
                &edge.source,
                &edge.target,
                edge.label.as_deref().unwrap_or("related_to"),
                edge.weight
            );
        }

        true
    }

    /// Export graph to JSON
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn to_json(&self) -> String {
        let nodes: Vec<_> = self.graph.node_indices()
            .filter_map(|idx| self.graph.node_weight(idx))
            .map(|n| serde_json::json!({
                "id": n.id,
                "label": n.label,
                "type": n.node_type,
                "weight": n.weight,
                "pageRank": n.page_rank
            }))
            .collect();

        let edges: Vec<_> = self.graph.edge_indices()
            .filter_map(|idx| {
                let (src, tgt) = self.graph.edge_endpoints(idx)?;
                let edge = self.graph.edge_weight(idx)?;
                let src_node = self.graph.node_weight(src)?;
                let tgt_node = self.graph.node_weight(tgt)?;
                Some(serde_json::json!({
                    "source": src_node.id,
                    "target": tgt_node.id,
                    "label": edge.label,
                    "weight": edge.weight
                }))
            })
            .collect();

        serde_json::json!({
            "nodes": nodes,
            "edges": edges
        }).to_string()
    }
}
