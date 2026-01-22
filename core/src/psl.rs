//! PSL (Probabilistic Soft Logic) Engine
//!
//! Implements consistency scoring using the formula:
//! C_score = 1 - (Σ wᵣ · dᵣ) / (Σ wᵣ)
//!
//! Where:
//! - wᵣ = rule weight
//! - dᵣ = rule distance (violation degree, 0-1)

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
use serde::{Deserialize, Serialize};
use std::time::Instant;

// ============================================================================
// PSL Rule Types
// ============================================================================

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PSLRule {
    pub id: String,
    pub name: String,
    pub weight: f64,
    pub rule_type: RuleType,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum RuleType {
    Transitivity,
    Symmetry,
    InverseRelation,
    NegationConflict,
    TemporalConsistency,
    Custom(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuleResult {
    pub rule_id: String,
    pub rule_name: String,
    pub weight: f64,
    pub distance: f64,      // 0 = satisfied, 1 = violated
    pub passed: bool,
    pub contribution: f64,  // weight * distance
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fact {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub confidence: f64,
    pub is_negated: bool,
}

// ============================================================================
// PSL Engine (WASM-exposed)
// ============================================================================

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub struct PSLEngine {
    rules: Vec<PSLRule>,
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
impl PSLEngine {
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen(constructor))]
    pub fn new() -> Self {
        Self {
            rules: Self::default_rules(),
        }
    }

    /// Compute consistency score for a set of facts
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn compute_consistency(&self, facts_json: &str) -> String {
        let start = Instant::now();
        
        let facts: Vec<Fact> = match serde_json::from_str(facts_json) {
            Ok(f) => f,
            Err(_) => return self.error_result("Invalid facts JSON"),
        };

        let mut results: Vec<RuleResult> = Vec::with_capacity(self.rules.len());
        let mut total_weight = 0.0;
        let mut weighted_distance = 0.0;

        for rule in &self.rules {
            let distance = self.evaluate_rule(rule, &facts);
            let contribution = rule.weight * distance;
            
            total_weight += rule.weight;
            weighted_distance += contribution;

            results.push(RuleResult {
                rule_id: rule.id.clone(),
                rule_name: rule.name.clone(),
                weight: rule.weight,
                distance,
                passed: distance < 0.5,
                contribution,
            });
        }

        // PSL consistency score
        let score = if total_weight > 0.0 {
            (1.0 - (weighted_distance / total_weight)).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let elapsed = start.elapsed().as_micros() as u64;

        serde_json::json!({
            "score": score,
            "passed": score >= 0.7,
            "total_weight": total_weight,
            "weighted_distance": weighted_distance,
            "rules": results,
            "fact_count": facts.len(),
            "latency_us": elapsed
        }).to_string()
    }

    /// Add a custom rule
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn add_rule(&mut self, id: &str, name: &str, weight: f64) {
        self.rules.push(PSLRule {
            id: id.to_string(),
            name: name.to_string(),
            weight,
            rule_type: RuleType::Custom(name.to_string()),
        });
    }

    /// Get rule count
    #[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
    pub fn rule_count(&self) -> usize {
        self.rules.len()
    }

    // ────────────────────────────────────────────────────────────
    // Rule Evaluation
    // ────────────────────────────────────────────────────────────

    fn evaluate_rule(&self, rule: &PSLRule, facts: &[Fact]) -> f64 {
        match &rule.rule_type {
            RuleType::Transitivity => self.eval_transitivity(facts),
            RuleType::Symmetry => self.eval_symmetry(facts),
            RuleType::InverseRelation => self.eval_inverse(facts),
            RuleType::NegationConflict => self.eval_negation(facts),
            RuleType::TemporalConsistency => self.eval_temporal(facts),
            RuleType::Custom(_) => 0.0, // Custom rules need external evaluation
        }
    }

    /// Transitivity: A→B, B→C implies A→C
    fn eval_transitivity(&self, facts: &[Fact]) -> f64 {
        use rustc_hash::FxHashMap;
        use rustc_hash::FxHashSet;
        
        // Build adjacency map
        let mut adj: FxHashMap<&str, FxHashSet<&str>> = FxHashMap::default();
        for fact in facts {
            adj.entry(&fact.subject).or_default().insert(&fact.object);
        }

        let mut violations = 0;
        let mut checks = 0;

        for (a, b_set) in &adj {
            for b in b_set {
                if let Some(c_set) = adj.get(b) {
                    for c in c_set {
                        checks += 1;
                        // Check if A→C exists
                        if !adj.get(a).map(|s| s.contains(c)).unwrap_or(false) {
                            violations += 1;
                        }
                    }
                }
            }
        }

        if checks > 0 {
            violations as f64 / checks as f64
        } else {
            0.0
        }
    }

    /// Symmetry: for symmetric predicates, A rel B implies B rel A
    fn eval_symmetry(&self, facts: &[Fact]) -> f64 {
        const SYMMETRIC: &[&str] = &[
            "partners_with", "competes_with", "related_to", 
            "affiliated_with", "concurrent_with"
        ];

        let mut violations = 0;
        let mut checks = 0;

        for fact in facts {
            if SYMMETRIC.contains(&fact.predicate.as_str()) {
                checks += 1;
                // Check if inverse exists
                let has_inverse = facts.iter().any(|f| {
                    f.subject == fact.object && 
                    f.object == fact.subject &&
                    f.predicate == fact.predicate
                });
                if !has_inverse {
                    violations += 1;
                }
            }
        }

        if checks > 0 {
            violations as f64 / checks as f64
        } else {
            0.0
        }
    }

    /// Inverse relations: A employs B implies B employed_by A
    fn eval_inverse(&self, facts: &[Fact]) -> f64 {
        const INVERSES: &[(&str, &str)] = &[
            ("causes", "caused_by"),
            ("owns", "owned_by"),
            ("funds", "funded_by"),
            ("employs", "employed_by"),
            ("regulates", "regulated_by"),
            ("supplies", "supplied_by"),
            ("acquired", "acquired_by"),
            ("controls", "controlled_by"),
            ("invests_in", "invested_by"),
        ];

        let mut violations = 0;
        let mut checks = 0;

        for fact in facts {
            for (pred, inverse) in INVERSES {
                if fact.predicate == *pred {
                    checks += 1;
                    let has_inverse = facts.iter().any(|f| {
                        f.subject == fact.object &&
                        f.object == fact.subject &&
                        f.predicate == *inverse
                    });
                    if !has_inverse {
                        violations += 1;
                    }
                }
            }
        }

        if checks > 0 {
            violations as f64 / checks as f64
        } else {
            0.0
        }
    }

    /// Negation conflict: same triple with opposite negation
    fn eval_negation(&self, facts: &[Fact]) -> f64 {
        if facts.len() < 2 {
            return 0.0;
        }
        
        let mut conflicts = 0;
        let total = facts.len() * (facts.len() - 1) / 2;

        for i in 0..facts.len() {
            for j in (i + 1)..facts.len() {
                let f1 = &facts[i];
                let f2 = &facts[j];
                
                if f1.subject == f2.subject && 
                   f1.object == f2.object &&
                   f1.predicate == f2.predicate &&
                   f1.is_negated != f2.is_negated {
                    conflicts += 1;
                }
            }
        }

        if total > 0 {
            conflicts as f64 / total as f64
        } else {
            0.0
        }
    }

    /// Temporal consistency: no cycles in precedes relations
    fn eval_temporal(&self, facts: &[Fact]) -> f64 {
        use rustc_hash::FxHashMap;
        use rustc_hash::FxHashSet;
        
        // Build precedence graph
        let mut precedes: FxHashMap<&str, FxHashSet<&str>> = FxHashMap::default();
        
        for fact in facts {
            if fact.predicate == "precedes" {
                precedes.entry(&fact.subject).or_default().insert(&fact.object);
            }
        }

        let mut violations = 0;
        let mut checks = 0;

        // Check for cycles (A precedes B precedes A)
        for (a, b_set) in &precedes {
            for b in b_set {
                checks += 1;
                if precedes.get(b).map(|s| s.contains(a)).unwrap_or(false) {
                    violations += 1;
                }
            }
        }

        if checks > 0 {
            violations as f64 / checks as f64
        } else {
            0.0
        }
    }

    // ────────────────────────────────────────────────────────────
    // Helpers
    // ────────────────────────────────────────────────────────────

    fn default_rules() -> Vec<PSLRule> {
        vec![
            // Lower weights - these are "soft" constraints, not hard requirements
            PSLRule {
                id: "negation".into(),
                name: "Negation Conflicts".into(),
                weight: 2.0,  // High weight - actual contradictions are bad
                rule_type: RuleType::NegationConflict,
            },
            PSLRule {
                id: "symmetry".into(),
                name: "Symmetric Relations".into(),
                weight: 0.3,  // Low weight - missing symmetric edge is minor
                rule_type: RuleType::Symmetry,
            },
            PSLRule {
                id: "inverse".into(),
                name: "Inverse Relations".into(),
                weight: 0.2,  // Low weight - missing inverse is OK
                rule_type: RuleType::InverseRelation,
            },
            // Disabled by default - too strict for discovery graphs
            // PSLRule {
            //     id: "transitivity".into(),
            //     name: "Transitive Closure".into(),
            //     weight: 0.1,
            //     rule_type: RuleType::Transitivity,
            // },
            // PSLRule {
            //     id: "temporal".into(),
            //     name: "Temporal Consistency".into(),
            //     weight: 0.5,
            //     rule_type: RuleType::TemporalConsistency,
            // },
        ]
    }

    fn error_result(&self, msg: &str) -> String {
        serde_json::json!({
            "error": msg,
            "score": 0.0,
            "passed": false
        }).to_string()
    }
}

impl Default for PSLEngine {
    fn default() -> Self {
        Self::new()
    }
}
