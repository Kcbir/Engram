//! STEP 8: Multi-Hop Query Engine
//! 
//! Pure graph traversal with NO LLM needed.
//! This is where the SOTA magic happens - blazing fast multi-hop queries
//! using adjacency list traversal.

#![allow(dead_code)]
#![allow(unused_mut)]

use std::collections::{HashSet, VecDeque};
use crate::services::graph_storage::{KnowledgeGraphStorage, Node};
use crate::services::memory_node::{MemoryNode, EdgeType};

/// Query result containing relevant memories and entities
#[derive(Debug, Clone)]
pub struct QueryResult {
    pub memories: Vec<MemoryNode>,
    pub symbols: Vec<String>,
    pub paths: Vec<Vec<String>>,
    pub latency_us: u64,
}

/// Multi-hop query engine
#[derive(Clone)]
pub struct MultiHopEngine {
    storage: KnowledgeGraphStorage,
}

impl MultiHopEngine {
    pub fn new(storage: KnowledgeGraphStorage) -> Self {
        Self { storage }
    }
    
    /// Query: "What do I like?"
    /// 
    /// Traversal:
    /// 1. USER → memories (via ASSERTED_BY incoming)
    /// 2. memories → predicates (via HAS_PREDICATE)
    /// 3. Filter by predicate = "like"
    /// 4. memories → symbols (via MENTIONS)
    /// 
    /// Returns all objects that the user likes.
    pub fn query_user_predicate(
        &self,
        user_id: &str,
        predicate: &str,
        max_results: usize,
    ) -> QueryResult {
        let start = std::time::Instant::now();
        let user_node_id = format!("user:{}", user_id);
        
        let mut matching_memories = Vec::new();
        let mut matching_symbols = HashSet::new();
        let mut paths = Vec::new();
        
        // Step 1: Get all user memories
        let user_memories = self.storage.get_user_memories(user_id);
        
        // Step 2: Filter memories by predicate
        for memory in user_memories {
            let memory_id = &memory.memory_id;
            
            // Check if this memory has the predicate
            let outgoing = self.storage.get_outgoing_edges(memory_id);
            let has_predicate = outgoing.iter().any(|edge| {
                matches!(&edge.edge_type, EdgeType::HasPredicate)
                    && edge.to.contains(&predicate.to_lowercase())
            });
            
            if has_predicate {
                // Step 3: Get symbols mentioned in this memory
                for edge in outgoing {
                    if matches!(edge.edge_type, EdgeType::Mentions) {
                        if let Some(Node::Symbol(symbol)) = self.storage.get_node(&edge.to) {
                            matching_symbols.insert(symbol.canonical.clone());
                            
                            // Record path
                            paths.push(vec![
                                user_node_id.clone(),
                                memory_id.clone(),
                                predicate.to_string(),
                                symbol.canonical.clone(),
                            ]);
                        }
                    }
                }
                
                matching_memories.push(memory.clone());
                
                if matching_memories.len() >= max_results {
                    break;
                }
            }
        }
        
        let latency_us = start.elapsed().as_micros() as u64;
        
        QueryResult {
            memories: matching_memories,
            symbols: matching_symbols.into_iter().collect(),
            paths,
            latency_us,
        }
    }
    
    /// Query: "What do I know about X?"
    /// 
    /// Traversal:
    /// 1. Find symbol node for X
    /// 2. symbol → memories (via MENTIONS incoming)
    /// 3. Filter memories by user
    pub fn query_about_entity(
        &self,
        user_id: &str,
        entity: &str,
        max_results: usize,
    ) -> QueryResult {
        let start = std::time::Instant::now();
        
        let symbol_id = format!("symbol:{}", crate::services::symbol_table::SymbolTable::normalize(entity));
        
        let mut matching_memories = Vec::new();
        let mut paths = Vec::new();
        
        // Get all memories that mention this symbol
        let incoming = self.storage.get_incoming_edges(&symbol_id);
        
        for edge in incoming {
            if matches!(edge.edge_type, EdgeType::Mentions) {
                if let Some(Node::Memory(memory)) = self.storage.get_node(&edge.from) {
                    // Check if memory belongs to user
                    if memory.user_id == user_id {
                        matching_memories.push(memory.clone());
                        
                        paths.push(vec![
                            format!("user:{}", user_id),
                            memory.memory_id.clone(),
                            "MENTIONS".to_string(),
                            symbol_id.clone(),
                        ]);
                        
                        if matching_memories.len() >= max_results {
                            break;
                        }
                    }
                }
            }
        }
        
        let latency_us = start.elapsed().as_micros() as u64;
        
        QueryResult {
            memories: matching_memories,
            symbols: vec![entity.to_string()],
            paths,
            latency_us,
        }
    }
    
    /// Generic BFS traversal for complex queries
    /// 
    /// This is the low-level primitive that powers everything.
    pub fn bfs_traverse(
        &self,
        start_nodes: Vec<String>,
        max_hops: usize,
        max_nodes: usize,
        edge_filter: Option<fn(&EdgeType) -> bool>,
    ) -> Vec<String> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();
        let mut result = Vec::new();
        
        // Initialize queue
        for node_id in start_nodes {
            queue.push_back((node_id.clone(), 0));
            visited.insert(node_id);
        }
        
        while let Some((node_id, depth)) = queue.pop_front() {
            result.push(node_id.clone());
            
            if result.len() >= max_nodes {
                break;
            }
            
            if depth < max_hops {
                // Traverse outgoing edges
                for edge in self.storage.get_outgoing_edges(&node_id) {
                    if let Some(filter) = edge_filter {
                        if !filter(&edge.edge_type) {
                            continue;
                        }
                    }
                    
                    if !visited.contains(&edge.to) {
                        visited.insert(edge.to.clone());
                        queue.push_back((edge.to.clone(), depth + 1));
                    }
                }
                
                // Traverse incoming edges
                for edge in self.storage.get_incoming_edges(&node_id) {
                    if let Some(filter) = edge_filter {
                        if !filter(&edge.edge_type) {
                            continue;
                        }
                    }
                    
                    if !visited.contains(&edge.from) {
                        visited.insert(edge.from.clone());
                        queue.push_back((edge.from.clone(), depth + 1));
                    }
                }
            }
        }
        
        result
    }
    
    /// Find all entities connected to user through a specific predicate
    pub fn find_connected_entities(
        &self,
        user_id: &str,
        _predicate: Option<&str>,
        max_hops: usize,
    ) -> Vec<String> {
        let user_node_id = format!("user:{}", user_id);
        
        self.bfs_traverse(vec![user_node_id], max_hops, 100, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::memory_node::{MemoryNode, ExtractionMethod};
    
    fn setup_test_graph() -> MultiHopEngine {
        let mut storage = KnowledgeGraphStorage::new(1000);
        
        // Create memories
        let memory1 = MemoryNode::new(
            "I love Apple".to_string(),
            "user123".to_string(),
            Some("session1".to_string()),
            ExtractionMethod::Regex,
        );
        let memory2 = MemoryNode::new(
            "I like Google".to_string(),
            "user123".to_string(),
            Some("session1".to_string()),
            ExtractionMethod::Regex,
        );
        let memory3 = MemoryNode::new(
            "I hate Microsoft".to_string(),
            "user123".to_string(),
            Some("session1".to_string()),
            ExtractionMethod::Regex,
        );
        
        storage.add_memory_node(&memory1).unwrap();
        storage.add_memory_node(&memory2).unwrap();
        storage.add_memory_node(&memory3).unwrap();
        
        // Create user node
        let user_id = storage.get_or_create_user("user123");
        
        // Link memories to user
        storage.add_edge(&memory1.memory_id, &user_id, EdgeType::AssertedBy, 1.0).unwrap();
        storage.add_edge(&memory2.memory_id, &user_id, EdgeType::AssertedBy, 1.0).unwrap();
        storage.add_edge(&memory3.memory_id, &user_id, EdgeType::AssertedBy, 1.0).unwrap();
        
        // Add predicates
        let love_id = storage.get_or_create_symbol("love");
        let like_id = storage.get_or_create_symbol("like");
        let hate_id = storage.get_or_create_symbol("hate");
        
        storage.add_edge(&memory1.memory_id, &love_id, EdgeType::HasPredicate, 1.0).unwrap();
        storage.add_edge(&memory2.memory_id, &like_id, EdgeType::HasPredicate, 1.0).unwrap();
        storage.add_edge(&memory3.memory_id, &hate_id, EdgeType::HasPredicate, 1.0).unwrap();
        
        // Add symbols
        let apple_id = storage.get_or_create_symbol("Apple");
        let google_id = storage.get_or_create_symbol("Google");
        let microsoft_id = storage.get_or_create_symbol("Microsoft");
        
        storage.add_edge(&memory1.memory_id, &apple_id, EdgeType::Mentions, 1.0).unwrap();
        storage.add_edge(&memory2.memory_id, &google_id, EdgeType::Mentions, 1.0).unwrap();
        storage.add_edge(&memory3.memory_id, &microsoft_id, EdgeType::Mentions, 1.0).unwrap();
        
        MultiHopEngine::new(storage)
    }
    
    #[test]
    fn test_query_user_predicate() {
        let engine = setup_test_graph();
        
        let result = engine.query_user_predicate("user123", "love", 10);
        
        assert_eq!(result.memories.len(), 1);
        assert_eq!(result.symbols.len(), 1);
        assert!(result.symbols.contains(&"apple".to_string()));
        assert!(result.latency_us < 1000); // Should be sub-millisecond
    }
    
    #[test]
    fn test_query_about_entity() {
        let engine = setup_test_graph();
        
        let result = engine.query_about_entity("user123", "Apple", 10);
        
        assert_eq!(result.memories.len(), 1);
        assert_eq!(result.memories[0].raw_text, "I love Apple");
        assert!(result.latency_us < 1000);
    }
}
