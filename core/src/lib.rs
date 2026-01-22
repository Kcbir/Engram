//! Engram Core - Memory Engine for AI Systems
//!
//! Rust core powering Engram. Compiles to WebAssembly or native.
//!
//! Performance targets:
//! - Graph operations: <1ms
//! - k-hop traversal: <5ms for 10k nodes
//! - Memory scoring: <2ms

mod graph;
mod reasoning;
mod psl;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
use serde::{Deserialize, Serialize};

pub use graph::*;
pub use reasoning::*;
pub use psl::*;

// ============================================================================
// WASM Entry Points (only compiled for wasm32)
// ============================================================================

/// Initialize the engine (call once on startup)
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn init() {
    // Future: Add panic hook for better debugging
    // console_error_panic_hook::set_once();
}

/// Create a new session graph
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn create_session(session_id: &str, max_nodes: usize) -> SessionHandle {
    SessionHandle::new(session_id, max_nodes)
}

// Native entry points
#[cfg(not(target_arch = "wasm32"))]
pub fn init() {
    // Native initialization
}

#[cfg(not(target_arch = "wasm32"))]
pub fn create_session(session_id: &str, max_nodes: usize) -> SessionHandle {
    SessionHandle::new(session_id, max_nodes)
}

// ============================================================================
// Core Types (exposed to JS when WASM, or native API)
// ============================================================================

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NodeData {
    id: String,
    label: String,
    node_type: String,
    weight: f64,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl NodeData {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(id: String, label: String, node_type: String) -> Self {
        Self { id, label, node_type, weight: 1.0 }
    }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn id(&self) -> String { self.id.clone() }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn label(&self) -> String { self.label.clone() }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn node_type(&self) -> String { self.node_type.clone() }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn weight(&self) -> f64 { self.weight }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EdgeData {
    source: String,
    target: String,
    label: String,
    weight: f64,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl EdgeData {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new(source: String, target: String, label: String, weight: f64) -> Self {
        Self { source, target, label, weight }
    }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn source(&self) -> String { self.source.clone() }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn target(&self) -> String { self.target.clone() }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn label(&self) -> String { self.label.clone() }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn weight(&self) -> f64 { self.weight }
}

/// Result of a reasoning operation
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReasoningResult {
    consistency_score: f64,
    facts_json: String,
    paths_json: String,
    latency_us: u64,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl ReasoningResult {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn consistency_score(&self) -> f64 { self.consistency_score }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn facts(&self) -> String {
        self.facts_json.clone()
    }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn paths(&self) -> String {
        self.paths_json.clone()
    }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn latency_us(&self) -> u64 { self.latency_us }
}

/// Verification result from PSL engine
#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VerificationResult {
    score: f64,
    passed: bool,
    violations_json: String,
    latency_us: u64,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl VerificationResult {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn score(&self) -> f64 { self.score }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn passed(&self) -> bool { self.passed }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn violations(&self) -> String { self.violations_json.clone() }
    
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(getter))]
    pub fn latency_us(&self) -> u64 { self.latency_us }
}
