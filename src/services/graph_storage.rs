//! STEP 7: Graph Storage Layer
//! 
//! High-performance in-memory graph storage using adjacency lists.
//! Optimized for:
//! - Fast traversal (microseconds)
//! - Append-only operations
//! - Simple queries
//! - NO complex ontologies or schemas

#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use anyhow::Result;
use crate::services::memory_node::{MemoryNode, Symbol, EdgeType};
use crate::services::symbol_table::SymbolTable;

/// Node ID type
pub type NodeId = String;

/// Edge representation
#[derive(Debug, Clone)]
pub struct Edge {
    pub from: NodeId,
    pub to: NodeId,
    pub edge_type: EdgeType,
    pub weight: f64,
    pub timestamp: u64,
}

/// Graph node types
#[derive(Debug, Clone)]
pub enum Node {
    Memory(MemoryNode),
    Symbol(Symbol),
    User { user_id: String },
}

/// High-performance graph storage
#[derive(Clone)]
pub struct KnowledgeGraphStorage {
    /// All nodes by ID
    nodes: Arc<RwLock<HashMap<NodeId, Node>>>,
    
    /// Adjacency list: node_id → outgoing edges
    outgoing: Arc<RwLock<HashMap<NodeId, Vec<Edge>>>>,
    
    /// Adjacency list: node_id → incoming edges
    incoming: Arc<RwLock<HashMap<NodeId, Vec<Edge>>>>,
    
    /// Symbol table for normalization
    symbols: Arc<RwLock<SymbolTable>>,
    
    /// Maximum nodes before eviction
    pub max_nodes: usize,
}

impl KnowledgeGraphStorage {
    pub fn new(max_nodes: usize) -> Self {
        Self {
            nodes: Arc::new(RwLock::new(HashMap::with_capacity(max_nodes))),
            outgoing: Arc::new(RwLock::new(HashMap::with_capacity(max_nodes))),
            incoming: Arc::new(RwLock::new(HashMap::with_capacity(max_nodes))),
            symbols: Arc::new(RwLock::new(SymbolTable::new())),
            max_nodes,
        }
    }
    
    /// Add a memory node
    pub fn add_memory_node(&self, memory: &MemoryNode) -> Result<()> {
        let node_id = memory.memory_id.clone();
        let mut nodes = self.nodes.write().unwrap();
        let mut outgoing = self.outgoing.write().unwrap();
        let mut incoming = self.incoming.write().unwrap();
        
        nodes.insert(node_id.clone(), Node::Memory(memory.clone()));
        outgoing.entry(node_id.clone()).or_insert_with(Vec::new);
        incoming.entry(node_id).or_insert_with(Vec::new);
        Ok(())
    }
    
    /// Get or create a symbol node
    pub fn get_or_create_symbol(&self, text: &str) -> NodeId {
        let mut symbols = self.symbols.write().unwrap();
        let symbol = symbols.get_or_create(text);
        let node_id = format!("symbol:{}", symbol.canonical);
        
        let mut nodes = self.nodes.write().unwrap();
        let mut outgoing = self.outgoing.write().unwrap();
        let mut incoming = self.incoming.write().unwrap();
        
        if !nodes.contains_key(&node_id) {
            nodes.insert(node_id.clone(), Node::Symbol(symbol.clone()));
            outgoing.entry(node_id.clone()).or_insert_with(Vec::new);
            incoming.entry(node_id.clone()).or_insert_with(Vec::new);
        }
        
        node_id
    }
    
    /// Get or create a user node
    pub fn get_or_create_user(&self, user_id: &str) -> NodeId {
        let node_id = format!("user:{}", user_id);
        
        let mut nodes = self.nodes.write().unwrap();
        let mut outgoing = self.outgoing.write().unwrap();
        let mut incoming = self.incoming.write().unwrap();
        
        if !nodes.contains_key(&node_id) {
            nodes.insert(
                node_id.clone(),
                Node::User { user_id: user_id.to_string() }
            );
            outgoing.entry(node_id.clone()).or_insert_with(Vec::new);
            incoming.entry(node_id.clone()).or_insert_with(Vec::new);
        }
        
        node_id
    }
    
    /// Add an edge between nodes
    pub fn add_edge(
        &self,
        from: &str,
        to: &str,
        edge_type: EdgeType,
        weight: f64,
    ) -> Result<()> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis() as u64;
        
        let edge = Edge {
            from: from.to_string(),
            to: to.to_string(),
            edge_type,
            weight,
            timestamp,
        };
        
        // Add to outgoing
        self.outgoing
            .write().unwrap()
            .entry(from.to_string())
            .or_insert_with(Vec::new)
            .push(edge.clone());
        
        // Add to incoming
        self.incoming
            .write().unwrap()
            .entry(to.to_string())
            .or_insert_with(Vec::new)
            .push(edge);
        
        Ok(())
    }
    
    /// Get outgoing edges from a node
    pub fn get_outgoing_edges(&self, node_id: &str) -> Vec<Edge> {
        self.outgoing
            .read().unwrap()
            .get(node_id)
            .map(|edges| edges.clone())
            .unwrap_or_default()
    }
    
    /// Get incoming edges to a node
    pub fn get_incoming_edges(&self, node_id: &str) -> Vec<Edge> {
        self.incoming
            .read().unwrap()
            .get(node_id)
            .map(|edges| edges.clone())
            .unwrap_or_default()
    }
    
    /// Get a node by ID
    pub fn get_node(&self, node_id: &str) -> Option<Node> {
        self.nodes.read().unwrap().get(node_id).cloned()
    }
    
    /// Get all memories for a user
    pub fn get_user_memories(&self, user_id: &str) -> Vec<MemoryNode> {
        let user_node_id = format!("user:{}", user_id);
        let mut memories = Vec::new();
        
        let nodes = self.nodes.read().unwrap();
        let incoming = self.incoming.read().unwrap();
        
        // Find all memories asserted by this user
        if let Some(edges) = incoming.get(&user_node_id) {
            for edge in edges {
                if matches!(edge.edge_type, EdgeType::AssertedBy) {
                    if let Some(Node::Memory(memory)) = nodes.get(&edge.from) {
                        memories.push(memory.clone());
                    }
                }
            }
        }
        
        // Sort by timestamp (newest first)
        memories.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        memories
    }
    
    /// Count nodes
    pub fn memory_count(&self) -> usize {
        self.nodes.read().unwrap().values()
            .filter(|n| matches!(n, Node::Memory(_)))
            .count()
    }
    
    pub fn symbol_count(&self) -> usize {
        self.symbols.read().unwrap().len()
    }
    
    pub fn edge_count(&self) -> usize {
        self.outgoing.read().unwrap().values()
            .map(|edges| edges.len())
            .sum()
    }
    
    /// Clear all data
    pub fn clear(&self) {
        self.nodes.write().unwrap().clear();
        self.outgoing.write().unwrap().clear();
        self.incoming.write().unwrap().clear();
        self.symbols.write().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::memory_node::ExtractionMethod;
    
    #[test]
    fn test_memory_storage() {
        let storage = KnowledgeGraphStorage::new(1000);
        
        let memory = MemoryNode::new(
            "I love Apple".to_string(),
            "user123".to_string(),
            Some("session456".to_string()),
            ExtractionMethod::Regex,
        );
        
        storage.add_memory_node(&memory).unwrap();
        
        assert_eq!(storage.memory_count(), 1);
        
        let retrieved = storage.get_node(&memory.memory_id).unwrap();
        match retrieved {
            Node::Memory(m) => assert_eq!(m.raw_text, "I love Apple"),
            _ => panic!("Wrong node type"),
        }
    }
    
    #[test]
    fn test_symbol_merging() {
        let storage = KnowledgeGraphStorage::new(1000);
        
        let id1 = storage.get_or_create_symbol("Apple");
        let id2 = storage.get_or_create_symbol("apple");
        let id3 = storage.get_or_create_symbol("APPLE");
        
        assert_eq!(id1, id2);
        assert_eq!(id2, id3);
        assert_eq!(storage.symbol_count(), 1);
    }
    
    #[test]
    fn test_edge_creation() {
        let storage = KnowledgeGraphStorage::new(1000);
        
        let memory = MemoryNode::new(
            "I love Apple".to_string(),
            "user123".to_string(),
            Some("session456".to_string()),
            ExtractionMethod::Regex,
        );
        
        storage.add_memory_node(&memory).unwrap();
        let user_id = storage.get_or_create_user("user123");
        
        storage.add_edge(
            &memory.memory_id,
            &user_id,
            EdgeType::AssertedBy,
            1.0
        ).unwrap();
        
        let outgoing = storage.get_outgoing_edges(&memory.memory_id);
        assert_eq!(outgoing.len(), 1);
        assert!(matches!(outgoing[0].edge_type, EdgeType::AssertedBy));
    }
    
    #[test]
    fn test_user_memories() {
        let storage = KnowledgeGraphStorage::new(1000);
        
        let memory1 = MemoryNode::new(
            "I love Apple".to_string(),
            "user123".to_string(),
            Some("session456".to_string()),
            ExtractionMethod::Regex,
        );
        let memory2 = MemoryNode::new(
            "I like Google".to_string(),
            "user123".to_string(),
            Some("session456".to_string()),
            ExtractionMethod::Regex,
        );
        
        storage.add_memory_node(&memory1).unwrap();
        storage.add_memory_node(&memory2).unwrap();
        
        let user_id = storage.get_or_create_user("user123");
        storage.add_edge(&memory1.memory_id, &user_id, EdgeType::AssertedBy, 1.0).unwrap();
        storage.add_edge(&memory2.memory_id, &user_id, EdgeType::AssertedBy, 1.0).unwrap();
        
        let memories = storage.get_user_memories("user123");
        assert_eq!(memories.len(), 2);
    }
}
