//! Reasoning Engine
//!
//! Extracts facts from graph, finds paths, computes consistency
//! Extended for Universal Memory Graph - stores preferences, events, decisions, context

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::Instant;
use crate::psl::{PSLEngine, Fact};

// ============================================================================
// Universal Fact Types (Beyond NER)
// ============================================================================

/// Category of fact - extends beyond named entities
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum FactCategory {
    /// Traditional NER: Tesla --[competes_with]--> BYD
    Entity,
    /// User preference: user_123 --[prefers]--> dark_mode
    Preference,
    /// Past event: user_123 --[lost_money_on]--> AAPL
    Event,
    /// Decision made: user_123 --[decided]--> sell_position
    Decision,
    /// Contextual info: session_abc --[discussed]--> tariff_impact
    Context,
    /// Sentiment: user_123 --[bullish_on]--> NVDA
    Sentiment,
    /// Memory/recall: user_123 --[mentioned]--> "meeting next Tuesday"
    Memory,
}

impl Default for FactCategory {
    fn default() -> Self {
        FactCategory::Entity
    }
}

/// Metadata for rich fact storage
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FactMetadata {
    /// Monetary amount if applicable: "$5000"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<String>,
    /// Date/time reference: "2024-11-15"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    /// Duration: "3 months"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    /// Location context
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    /// Intensity/strength: 0.0-1.0
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intensity: Option<f64>,
    /// Source of the fact: "user_input", "inferred", "wikidata"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_type: Option<String>,
    /// Session where fact was captured
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
    /// Timestamp of fact creation (Unix millis)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<u64>,
    /// TTL in seconds (for ephemeral facts)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ttl_seconds: Option<u64>,
    /// Custom key-value pairs
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub extra: std::collections::HashMap<String, String>,
}

/// Universal fact that can represent any knowledge type
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UniversalFact {
    pub id: String,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub confidence: f64,
    /// Category of this fact
    #[serde(default)]
    pub category: FactCategory,
    /// Rich metadata
    #[serde(default)]
    pub metadata: FactMetadata,
    /// Is this a negated fact
    #[serde(default)]
    pub is_negated: bool,
    /// Tenant/user namespace
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tenant_id: Option<String>,
}

impl UniversalFact {
    pub fn new_entity(subject: &str, predicate: &str, object: &str, confidence: f64) -> Self {
        Self {
            id: format!("fact_{}_{}", subject, object),
            subject: subject.to_string(),
            predicate: predicate.to_string(),
            object: object.to_string(),
            confidence,
            category: FactCategory::Entity,
            metadata: FactMetadata::default(),
            is_negated: false,
            tenant_id: None,
        }
    }

    pub fn new_preference(user_id: &str, predicate: &str, value: &str, intensity: f64) -> Self {
        Self {
            id: format!("pref_{}_{}_{}", user_id, predicate, value),
            subject: user_id.to_string(),
            predicate: predicate.to_string(),
            object: value.to_string(),
            confidence: intensity,
            category: FactCategory::Preference,
            metadata: FactMetadata {
                intensity: Some(intensity),
                ..Default::default()
            },
            is_negated: false,
            tenant_id: None,
        }
    }

    pub fn new_event(user_id: &str, predicate: &str, object: &str, date: Option<&str>, amount: Option<&str>) -> Self {
        Self {
            id: format!("evt_{}_{}_{}", user_id, predicate, object),
            subject: user_id.to_string(),
            predicate: predicate.to_string(),
            object: object.to_string(),
            confidence: 1.0,
            category: FactCategory::Event,
            metadata: FactMetadata {
                date: date.map(|s| s.to_string()),
                amount: amount.map(|s| s.to_string()),
                ..Default::default()
            },
            is_negated: false,
            tenant_id: None,
        }
    }

    pub fn new_sentiment(user_id: &str, sentiment: &str, target: &str, intensity: f64) -> Self {
        Self {
            id: format!("sent_{}_{}_{}", user_id, sentiment, target),
            subject: user_id.to_string(),
            predicate: sentiment.to_string(),
            object: target.to_string(),
            confidence: intensity,
            category: FactCategory::Sentiment,
            metadata: FactMetadata {
                intensity: Some(intensity),
                ..Default::default()
            },
            is_negated: false,
            tenant_id: None,
        }
    }

    /// Convert to PSL Fact for consistency scoring
    pub fn to_psl_fact(&self) -> Fact {
        Fact {
            subject: self.subject.clone(),
            predicate: self.predicate.clone(),
            object: self.object.clone(),
            confidence: self.confidence,
            is_negated: self.is_negated,
        }
    }

    /// Check if fact has expired based on TTL
    pub fn is_expired(&self, current_time_ms: u64) -> bool {
        if let (Some(created), Some(ttl)) = (self.metadata.created_at, self.metadata.ttl_seconds) {
            current_time_ms > created + (ttl * 1000)
        } else {
            false
        }
    }
}

// ============================================================================
// Legacy ExtractedFact (for backwards compatibility)
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExtractedFact {
    pub id: String,
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub confidence: f64,
    pub source: String,
}

impl From<UniversalFact> for ExtractedFact {
    fn from(uf: UniversalFact) -> Self {
        Self {
            id: uf.id,
            subject: uf.subject,
            predicate: uf.predicate,
            object: uf.object,
            confidence: uf.confidence,
            source: uf.metadata.source_type.unwrap_or_else(|| "graph".to_string()),
        }
    }
}

// ============================================================================
// Reasoning Result Types
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReasoningPath {
    pub id: String,
    pub nodes: Vec<String>,
    pub edges: Vec<String>,
    pub score: f64,
    pub length: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReasoningOutput {
    pub facts: Vec<ExtractedFact>,
    pub universal_facts: Vec<UniversalFact>,
    pub paths: Vec<ReasoningPath>,
    pub consistency_score: f64,
    pub summary: String,
    pub latency_us: u64,
}

/// API response for chat endpoint
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatResponse {
    pub answer: String,
    pub score: f64,
    pub verified: bool,
    pub facts_used: Vec<UniversalFact>,
    pub reasoning_trace: Option<ReasoningOutput>,
    pub latency_ms: u64,
}

/// Request modes for the API
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RequestMode {
    /// Normal chat response
    Chat,
    /// Chat with full reasoning trace
    Trace,
    /// Validate a statement against the graph
    Validate,
    /// Store/recall memories without LLM
    Memory,
}

impl Default for RequestMode {
    fn default() -> Self {
        RequestMode::Chat
    }
}

/// Chat request payload
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChatRequest {
    pub query: String,
    pub session_id: String,
    #[serde(default)]
    pub mode: RequestMode,
    /// Optional: specific entities to focus on
    #[serde(default)]
    pub entity_ids: Vec<String>,
    /// Optional: facts to inject into context
    #[serde(default)]
    pub inject_facts: Vec<UniversalFact>,
    /// Optional: user ID for preference/memory lookup
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
}

// ============================================================================
// Reasoning Engine (conditionally WASM-exposed)
// ============================================================================

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct ReasoningEngine {
    psl: PSLEngine,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl ReasoningEngine {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new() -> Self {
        Self {
            psl: PSLEngine::new(),
        }
    }

    /// Run full reasoning pipeline on a subgraph
    /// 
    /// Input: subgraph_json from SessionHandle.get_k_hop_subgraph()
    /// Returns: ReasoningOutput as JSON
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn reason(&self, subgraph_json: &str, entity_ids_json: &str, max_facts: usize, max_paths: usize) -> String {
        let start = Instant::now();

        // Parse inputs
        let subgraph: SubgraphData = match serde_json::from_str(subgraph_json) {
            Ok(s) => s,
            Err(e) => return self.error_result(&format!("Invalid subgraph: {}", e)),
        };

        let entity_ids: Vec<String> = serde_json::from_str(entity_ids_json).unwrap_or_default();

        // Stage 1: Extract facts from edges
        let facts = self.extract_facts(&subgraph, max_facts);

        // Stage 2: Find reasoning paths
        let paths = self.find_paths(&subgraph, &entity_ids, max_paths);

        // Stage 3: Compute PSL consistency
        let psl_facts: Vec<Fact> = facts.iter().map(|f| Fact {
            subject: f.subject.clone(),
            predicate: f.predicate.clone(),
            object: f.object.clone(),
            confidence: f.confidence,
            is_negated: false,
        }).collect();

        let psl_result: PSLResult = serde_json::from_str(
            &self.psl.compute_consistency(&serde_json::to_string(&psl_facts).unwrap_or_default())
        ).unwrap_or_default();

        // Generate summary
        let summary = self.generate_summary(&facts, &paths, psl_result.score);

        let elapsed = start.elapsed().as_micros() as u64;

        let output = ReasoningOutput {
            facts,
            universal_facts: vec![], // Populated when using universal fact extraction
            paths,
            consistency_score: psl_result.score,
            summary,
            latency_us: elapsed,
        };

        serde_json::to_string(&output).unwrap_or_default()
    }

    /// Quick consistency check without full reasoning
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn quick_consistency(&self, facts_json: &str) -> f64 {
        let result: PSLResult = serde_json::from_str(
            &self.psl.compute_consistency(facts_json)
        ).unwrap_or_default();
        result.score
    }

    /// Check consistency of UniversalFacts
    pub fn check_universal_facts(&self, facts: &[UniversalFact]) -> f64 {
        let psl_facts: Vec<Fact> = facts.iter().map(|f| f.to_psl_fact()).collect();
        let json = serde_json::to_string(&psl_facts).unwrap_or_default();
        self.quick_consistency(&json)
    }

    // ────────────────────────────────────────────────────────────
    // Internal Methods
    // ────────────────────────────────────────────────────────────

    fn extract_facts(&self, subgraph: &SubgraphData, max_facts: usize) -> Vec<ExtractedFact> {
        let mut facts: Vec<ExtractedFact> = Vec::with_capacity(max_facts);

        // Sort edges by weight (highest first)
        let mut edges = subgraph.edges.clone();
        edges.sort_by(|a, b| b.weight.partial_cmp(&a.weight).unwrap_or(std::cmp::Ordering::Equal));

        for (i, edge) in edges.iter().take(max_facts).enumerate() {
            // Find node labels
            let source_label = subgraph.nodes.iter()
                .find(|n| n.id == edge.source)
                .map(|n| n.label.clone())
                .unwrap_or_else(|| edge.source.clone());

            let target_label = subgraph.nodes.iter()
                .find(|n| n.id == edge.target)
                .map(|n| n.label.clone())
                .unwrap_or_else(|| edge.target.clone());

            facts.push(ExtractedFact {
                id: format!("fact_{}", i),
                subject: source_label,
                predicate: edge.label.clone(),
                object: target_label,
                confidence: edge.weight,
                source: "graph".into(),
            });
        }

        facts
    }

    fn find_paths(&self, subgraph: &SubgraphData, entity_ids: &[String], max_paths: usize) -> Vec<ReasoningPath> {
        let mut paths: Vec<ReasoningPath> = Vec::with_capacity(max_paths);

        // Simple: find direct connections between entity pairs
        for i in 0..entity_ids.len() {
            if paths.len() >= max_paths {
                break;
            }
            for j in (i + 1)..entity_ids.len() {
                if paths.len() >= max_paths {
                    break;
                }

                let source = &entity_ids[i];
                let target = &entity_ids[j];

                // Check for direct edge
                if let Some(edge) = subgraph.edges.iter().find(|e| 
                    (e.source == *source && e.target == *target) ||
                    (e.source == *target && e.target == *source)
                ) {
                    paths.push(ReasoningPath {
                        id: format!("path_{}", paths.len()),
                        nodes: vec![source.clone(), target.clone()],
                        edges: vec![edge.label.clone()],
                        score: edge.weight,
                        length: 1,
                    });
                }

                // Check for 2-hop paths
                for mid_node in &subgraph.nodes {
                    if &mid_node.id == source || &mid_node.id == target {
                        continue;
                    }

                    let edge1 = subgraph.edges.iter().find(|e|
                        (e.source == *source && e.target == mid_node.id) ||
                        (e.target == *source && e.source == mid_node.id)
                    );
                    let edge2 = subgraph.edges.iter().find(|e|
                        (e.source == mid_node.id && e.target == *target) ||
                        (e.target == mid_node.id && e.source == *target)
                    );

                    if let (Some(e1), Some(e2)) = (edge1, edge2) {
                        let score = (e1.weight + e2.weight) / 2.0;
                        paths.push(ReasoningPath {
                            id: format!("path_{}", paths.len()),
                            nodes: vec![source.clone(), mid_node.id.clone(), target.clone()],
                            edges: vec![e1.label.clone(), e2.label.clone()],
                            score,
                            length: 2,
                        });
                        
                        if paths.len() >= max_paths {
                            break;
                        }
                    }
                }
            }
        }

        // Sort by score
        paths.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        paths
    }

    fn generate_summary(&self, facts: &[ExtractedFact], paths: &[ReasoningPath], score: f64) -> String {
        let mut lines: Vec<String> = Vec::new();

        lines.push(format!("## Reasoning Summary"));
        lines.push(format!("- **Facts extracted**: {}", facts.len()));
        lines.push(format!("- **Paths found**: {}", paths.len()));
        lines.push(format!("- **Consistency score**: {:.1}%", score * 100.0));

        if !facts.is_empty() {
            lines.push(String::new());
            lines.push(format!("### Top Facts:"));
            for fact in facts.iter().take(5) {
                lines.push(format!(
                    "- {} → {} → {} ({:.0}%)",
                    fact.subject, fact.predicate, fact.object, fact.confidence * 100.0
                ));
            }
        }

        if !paths.is_empty() {
            lines.push(String::new());
            lines.push(format!("### Key Paths:"));
            for path in paths.iter().take(3) {
                lines.push(format!(
                    "- {} ({:.0}%)",
                    path.nodes.join(" → "), path.score * 100.0
                ));
            }
        }

        lines.join("\n")
    }

    fn error_result(&self, msg: &str) -> String {
        serde_json::json!({
            "error": msg,
            "facts": [],
            "paths": [],
            "consistency_score": 0.0,
            "summary": msg
        }).to_string()
    }
}

impl Default for ReasoningEngine {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Internal Types
// ============================================================================

#[derive(Clone, Debug, Deserialize)]
struct SubgraphData {
    nodes: Vec<SubgraphNode>,
    edges: Vec<SubgraphEdge>,
}

#[derive(Clone, Debug, Deserialize)]
struct SubgraphNode {
    id: String,
    label: String,
    #[serde(rename = "node_type", default)]
    _node_type: String,
}

#[derive(Clone, Debug, Deserialize)]
struct SubgraphEdge {
    source: String,
    target: String,
    label: String,
    weight: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
struct PSLResult {
    score: f64,
    #[serde(default)]
    _passed: bool,
}
