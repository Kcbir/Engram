//! STEP 3: Regex-Based Entity Extractor
//! 
//! Fast, deterministic pattern matching for common structures:
//! - First person pronouns (I, me, my)
//! - Simple predicates (like, love, hate, think, believe)
//! - Subject-Verb-Object patterns

#![allow(dead_code)]

use regex::Regex;
use lazy_static::lazy_static;
use crate::services::memory_node::ExtractionMetadata;

lazy_static! {
    // First person patterns
    static ref FIRST_PERSON: Regex = Regex::new(
        r"(?i)\b(I|me|my|mine|myself)\b"
    ).unwrap();
    
    // Simple predicate patterns: "I [verb] [object]"
    static ref I_VERB_PATTERN: Regex = Regex::new(
        r"(?i)^I\s+(love|like|hate|enjoy|prefer|want|need|think|believe|feel|know|understand|remember|forget)\s+(.+?)(?:\.|,|;|!|\?|$)"
    ).unwrap();
    
    // Possessive patterns: "my [noun]"
    static ref MY_PATTERN: Regex = Regex::new(
        r"(?i)\bmy\s+([a-zA-Z0-9_\-]+(?:\s+[a-zA-Z0-9_\-]+)?)"
    ).unwrap();
    
    // General subject-verb-object patterns
    static ref SVO_PATTERN: Regex = Regex::new(
        r"(?i)([A-Z][a-zA-Z0-9\s]+?)\s+(is|are|was|were|has|have|does|do|can|will|would|could|should)\s+(.+?)(?:\.|,|;|!|\?|$)"
    ).unwrap();
    
    // Action patterns: "[Subject] [action_verb] [object]"
    static ref ACTION_PATTERN: Regex = Regex::new(
        r"(?i)([A-Z][a-zA-Z0-9\s]+?)\s+(announced|released|launched|created|built|developed|designed|invented|founded|acquired|bought|sold)\s+(.+?)(?:\.|,|;|!|\?|$)"
    ).unwrap();
}

/// Regex-based extractor - extremely fast, no ML
pub struct RegexExtractor;

impl RegexExtractor {
    pub fn new() -> Self {
        Self
    }
    
    /// Extract metadata from text using regex patterns
    /// Returns None if no patterns match
    pub fn extract(&self, text: &str) -> Option<ExtractionMetadata> {
        let mut metadata = ExtractionMetadata {
            extractor: "regex".to_string(),
            ..Default::default()
        };
        
        // Check for first person
        metadata.first_person = FIRST_PERSON.is_match(text);
        
        // Try "I [verb] [object]" pattern
        if let Some(caps) = I_VERB_PATTERN.captures(text) {
            metadata.subject = Some("USER".to_string());
            metadata.predicate = Some(caps[1].trim().to_lowercase());
            metadata.object = Some(caps[2].trim().to_string());
            metadata.confidence = Some(0.95);
            return Some(metadata);
        }
        
        // Try "my [noun]" pattern
        if let Some(caps) = MY_PATTERN.captures(text) {
            metadata.subject = Some("USER".to_string());
            metadata.predicate = Some("owns".to_string());
            metadata.object = Some(caps[1].trim().to_string());
            metadata.confidence = Some(0.85);
            return Some(metadata);
        }
        
        // Try general SVO pattern
        if let Some(caps) = SVO_PATTERN.captures(text) {
            metadata.subject = Some(caps[1].trim().to_string());
            metadata.predicate = Some(caps[2].trim().to_lowercase());
            metadata.object = Some(caps[3].trim().to_string());
            metadata.confidence = Some(0.75);
            return Some(metadata);
        }
        
        // Try action pattern
        if let Some(caps) = ACTION_PATTERN.captures(text) {
            metadata.subject = Some(caps[1].trim().to_string());
            metadata.predicate = Some(caps[2].trim().to_lowercase());
            metadata.object = Some(caps[3].trim().to_string());
            metadata.confidence = Some(0.90);
            return Some(metadata);
        }
        
        // Return metadata even if no patterns matched (for first_person flag)
        if metadata.first_person {
            Some(metadata)
        } else {
            None
        }
    }
    
    /// Extract all entities mentioned in text
    pub fn extract_entities(&self, text: &str) -> Vec<String> {
        let mut entities = Vec::new();
        
        // Extract from patterns
        if let Some(metadata) = self.extract(text) {
            if let Some(subject) = metadata.subject {
                if subject != "USER" {
                    entities.push(subject);
                }
            }
            if let Some(object) = metadata.object {
                entities.push(object);
            }
        }
        
        entities
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_i_love_pattern() {
        let extractor = RegexExtractor::new();
        let metadata = extractor.extract("I love Apple").unwrap();
        
        assert_eq!(metadata.subject, Some("USER".to_string()));
        assert_eq!(metadata.predicate, Some("love".to_string()));
        assert_eq!(metadata.object, Some("Apple".to_string()));
        assert!(metadata.confidence.unwrap() > 0.9);
        assert!(metadata.first_person);
    }
    
    #[test]
    fn test_i_like_pattern() {
        let extractor = RegexExtractor::new();
        let metadata = extractor.extract("I like pizza and pasta").unwrap();
        
        assert_eq!(metadata.subject, Some("USER".to_string()));
        assert_eq!(metadata.predicate, Some("like".to_string()));
        assert_eq!(metadata.object, Some("pizza and pasta".to_string()));
    }
    
    #[test]
    fn test_i_hate_pattern() {
        let extractor = RegexExtractor::new();
        let metadata = extractor.extract("I hate Mondays").unwrap();
        
        assert_eq!(metadata.predicate, Some("hate".to_string()));
        assert_eq!(metadata.object, Some("Mondays".to_string()));
    }
    
    #[test]
    fn test_possessive_pattern() {
        let extractor = RegexExtractor::new();
        let metadata = extractor.extract("my favorite color is blue").unwrap();
        
        assert_eq!(metadata.subject, Some("USER".to_string()));
        assert_eq!(metadata.predicate, Some("owns".to_string()));
        assert!(metadata.object.as_ref().unwrap().contains("favorite"));
    }
    
    #[test]
    fn test_action_pattern() {
        let extractor = RegexExtractor::new();
        let metadata = extractor.extract("Apple announced iPhone 15").unwrap();
        
        assert_eq!(metadata.subject, Some("Apple".to_string()));
        assert_eq!(metadata.predicate, Some("announced".to_string()));
        assert_eq!(metadata.object, Some("iPhone 15".to_string()));
    }
    
    #[test]
    fn test_no_match() {
        let extractor = RegexExtractor::new();
        let result = extractor.extract("Hello world");
        
        assert!(result.is_none());
    }
    
    #[test]
    fn test_entity_extraction() {
        let extractor = RegexExtractor::new();
        let entities = extractor.extract_entities("I love Apple");
        
        assert_eq!(entities.len(), 1);
        assert_eq!(entities[0], "Apple");
    }
}
