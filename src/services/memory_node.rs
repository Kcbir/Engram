//! STEP 1: Core Data Structures
//! 
//! Memory Node - The foundational unit of the knowledge graph.
//! Every input creates exactly one memory node with lossless storage.

#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::time::{SystemTime, UNIX_EPOCH};

/// Core memory node - stores raw text with metadata
/// Supports memory branching: Plane 0 (base) + Plane 1 (session branches)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryNode {
    /// Unique identifier for this memory
    pub memory_id: String,
    
    /// Raw, unprocessed text exactly as received
    pub raw_text: String,
    
    /// User who created this memory
    pub user_id: String,
    
    /// Session context (None = base memory, Some = branch memory)
    pub session_id: Option<String>,
    
    /// Branch identifier (derived from session_id if present)
    pub branch_id: Option<String>,
    
    /// Reference to base memory snapshot (for branch memory)
    pub base_snapshot_id: Option<String>,
    
    /// How entities were extracted
    pub extraction_method: ExtractionMethod,
    
    /// UTC timestamp in milliseconds
    pub timestamp: u64,
}

impl MemoryNode {
    /// Create a new memory node from raw text
    /// If session_id is provided, creates branch memory (Plane 1)
    /// Otherwise creates base memory (Plane 0)
    pub fn new(
        raw_text: String,
        user_id: String,
        session_id: Option<String>,
        extraction_method: ExtractionMethod,
    ) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards")
            .as_millis() as u64;
        
        let branch_id = session_id.as_ref().map(|sid| {
            format!("branch_{}_{}", user_id, sid)
        });
        
        Self {
            memory_id: Uuid::new_v4().to_string(),
            raw_text,
            user_id,
            session_id,
            branch_id,
            base_snapshot_id: None, // Set during persistence
            extraction_method,
            timestamp,
        }
    }
    
    /// Check if this is branch memory (Plane 1) vs base memory (Plane 0)
    pub fn is_branch_memory(&self) -> bool {
        self.session_id.is_some()
    }
    
    /// Get memory age in milliseconds
    pub fn age_ms(&self) -> u64 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("Time went backwards")
            .as_millis() as u64;
        now.saturating_sub(self.timestamp)
    }
}

/// Symbol node - represents normalized entities/concepts
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Symbol {
    /// Canonical form of the symbol (normalized)
    pub canonical: String,
    
    /// Original forms seen in text
    pub aliases: Vec<String>,
    
    /// Frequency of this symbol across all memories
    pub frequency: u32,
    
    /// Optional type hint from extractors
    pub type_hint: Option<String>,
}

impl Symbol {
    /// Create new symbol with canonical form
    pub fn new(canonical: String) -> Self {
        Self {
            canonical,
            aliases: Vec::new(),
            frequency: 1,
            type_hint: None,
        }
    }
    
    /// Normalize text to canonical form
    /// - Lowercase
    /// - Unicode normalization
    /// - Trim whitespace
    pub fn normalize(text: &str) -> String {
        use unicode_normalization::UnicodeNormalization;
        text.trim()
            .nfkc()
            .collect::<String>()
            .to_lowercase()
    }
    
    /// Add an alias (original form)
    pub fn add_alias(&mut self, alias: String) {
        if !self.aliases.contains(&alias) {
            self.aliases.push(alias);
        }
    }
    
    /// Increment frequency
    pub fn increment(&mut self) {
        self.frequency = self.frequency.saturating_add(1);
    }
}

/// Edge types in the knowledge graph
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum EdgeType {
    /// Memory was asserted by user
    AssertedBy,
    
    /// Memory contains this predicate
    HasPredicate,
    
    /// Memory mentions this symbol
    Mentions,
    
    /// Subject-Predicate-Object relationship
    Relation {
        predicate: String,
    },
    
    /// Temporal ordering
    Before,
    After,
    
    /// Co-occurrence
    CoOccurs,
}

impl EdgeType {
    /// Get edge label for storage
    pub fn label(&self) -> String {
        match self {
            EdgeType::AssertedBy => "ASSERTED_BY".to_string(),
            EdgeType::HasPredicate => "HAS_PREDICATE".to_string(),
            EdgeType::Mentions => "MENTIONS".to_string(),
            EdgeType::Relation { predicate } => predicate.to_uppercase(),
            EdgeType::Before => "BEFORE".to_string(),
            EdgeType::After => "AFTER".to_string(),
            EdgeType::CoOccurs => "CO_OCCURS".to_string(),
        }
    }
}

/// Extraction metadata - optional enrichment from extractors
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ExtractionMetadata {
    /// Detected subject (if any)
    pub subject: Option<String>,
    
    /// Detected predicate/verb (if any)
    pub predicate: Option<String>,
    
    /// Detected object (if any)
    pub object: Option<String>,
    
    /// First-person detected (I, me, my)
    pub first_person: bool,
    
    /// Confidence scores from extractors
    pub confidence: Option<f32>,
    
    /// Source of extraction
    pub extractor: String,
}

/// Extraction method used for this memory
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ExtractionMethod {
    /// Deterministic regex-based extraction (Plane 0)
    Regex,
    /// LLM-based extraction with personalized rules (Plane 1 only)
    LLM,
    /// Hybrid: regex base + LLM enrichment
    Hybrid,
}

impl Default for ExtractionMethod {
    fn default() -> Self {
        ExtractionMethod::Regex
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_memory_node_base() {
        // Base memory (Plane 0) - no session_id
        let memory = MemoryNode::new(
            "I love Apple".to_string(),
            "user123".to_string(),
            None,
            ExtractionMethod::Regex,
        );
        
        assert_eq!(memory.raw_text, "I love Apple");
        assert_eq!(memory.user_id, "user123");
        assert!(memory.session_id.is_none());
        assert!(memory.branch_id.is_none());
        assert!(!memory.is_branch_memory());
    }
    
    #[test]
    fn test_memory_node_branch() {
        // Branch memory (Plane 1) - with session_id
        let memory = MemoryNode::new(
            "TSLA to the moon".to_string(),
            "user123".to_string(),
            Some("session456".to_string()),
            ExtractionMethod::LLM,
        );
        
        assert_eq!(memory.raw_text, "TSLA to the moon");
        assert!(memory.session_id.is_some());
        assert_eq!(memory.branch_id, Some("branch_user123_session456".to_string()));
        assert!(memory.is_branch_memory());
    }
    
    #[test]
    fn test_symbol_normalization() {
        assert_eq!(Symbol::normalize("Apple"), "apple");
        assert_eq!(Symbol::normalize("  APPLE  "), "apple");
        assert_eq!(Symbol::normalize("Café"), "café");
    }
    
    #[test]
    fn test_symbol_merging() {
        let mut symbol = Symbol::new("apple".to_string());
        symbol.add_alias("Apple".to_string());
        symbol.add_alias("APPLE".to_string());
        
        assert_eq!(symbol.canonical, "apple");
        assert_eq!(symbol.aliases.len(), 2);
    }
    
    #[test]
    fn test_edge_type_labels() {
        assert_eq!(EdgeType::AssertedBy.label(), "ASSERTED_BY");
        assert_eq!(EdgeType::Mentions.label(), "MENTIONS");
        assert_eq!(
            EdgeType::Relation { predicate: "loves".to_string() }.label(),
            "LOVES"
        );
    }
}
