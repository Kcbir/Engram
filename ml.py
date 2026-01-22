#!/usr/bin/env python3
"""
Engram ML Service - Unified NLP Pipeline

This is THE ONLY Python service. It provides:
1. GLiNER2 - Entity extraction (person, company, technology, etc.)
2. spaCy - Linguistic analysis (predicates, noun chunks, dependencies)
3. Nomic - 256-dim embeddings for semantic search

Runs on port 8081, called by Rust API server.

Usage:
    python ml.py
    
Environment:
    ML_PORT=8081 (default)
    CUDA_VISIBLE_DEVICES=0 (optional, for GPU)
"""

import os
import sys
import time
import logging
from typing import List, Dict, Optional, Tuple
from contextlib import asynccontextmanager

import torch
import numpy as np
from fastapi import FastAPI, HTTPException
from pydantic import BaseModel
import uvicorn

# ============================================================================
# Configuration
# ============================================================================

PORT = int(os.getenv("ML_PORT", "8081"))
HOST = os.getenv("ML_HOST", "0.0.0.0")

# Model configs
GLINER_MODEL = "urchade/gliner_base"  # Stable GLiNER model
SPACY_MODEL = "en_core_web_sm"
NOMIC_MODEL = "nomic-ai/nomic-embed-text-v1.5"
EMBEDDING_DIM = 256  # Truncated from 768 for efficiency

# GLiNER entity types
ENTITY_TYPES = [
    "person", "company", "organization", "product", "location", "technology",
    "concept", "event", "date", "time", "money", "programming_language",
    "framework", "library", "tool", "service", "skill"
]

# Logging
logging.basicConfig(
    level=logging.INFO,
    format='[ML] %(asctime)s - %(levelname)s - %(message)s'
)
logger = logging.getLogger(__name__)

# ============================================================================
# Global Model State
# ============================================================================

class Models:
    gliner = None
    spacy = None
    nomic_model = None
    nomic_tokenizer = None
    
    gliner_ready = False
    spacy_ready = False
    nomic_ready = False

models = Models()

# ============================================================================
# Model Loading
# ============================================================================

def load_gliner():
    """Load GLiNER model for entity extraction"""
    logger.info(f"Loading GLiNER: {GLINER_MODEL}...")
    start = time.time()
    
    try:
        from gliner import GLiNER
        models.gliner = GLiNER.from_pretrained(GLINER_MODEL)
        models.gliner_ready = True
        logger.info(f"✅ GLiNER loaded in {time.time() - start:.2f}s")
    except Exception as e:
        logger.error(f"❌ GLiNER failed: {e}")
        # Continue without GLiNER - regex still works

def load_spacy():
    """Load spaCy model for linguistic analysis"""
    logger.info(f"Loading spaCy: {SPACY_MODEL}...")
    start = time.time()
    
    try:
        import spacy
        try:
            models.spacy = spacy.load(SPACY_MODEL)
        except OSError:
            logger.info("Downloading spaCy model...")
            os.system(f"python -m spacy download {SPACY_MODEL}")
            models.spacy = spacy.load(SPACY_MODEL)
        
        models.spacy_ready = True
        logger.info(f"✅ spaCy loaded in {time.time() - start:.2f}s")
    except Exception as e:
        logger.error(f"❌ spaCy failed: {e}")

def load_nomic():
    """Load Nomic embedding model"""
    logger.info(f"Loading Nomic: {NOMIC_MODEL}...")
    start = time.time()
    
    try:
        from transformers import AutoModel, AutoTokenizer
        import torch
        
        # Load model directly from transformers
        models.nomic_model = AutoModel.from_pretrained(
            NOMIC_MODEL,
            trust_remote_code=True
        )
        models.nomic_tokenizer = AutoTokenizer.from_pretrained(
            NOMIC_MODEL,
            trust_remote_code=True
        )
        
        # Move to GPU if available
        if torch.cuda.is_available():
            models.nomic_model = models.nomic_model.cuda()
            logger.info("Using GPU for Nomic embeddings")
        
        models.nomic_ready = True
        logger.info(f"✅ Nomic loaded in {time.time() - start:.2f}s")
    except Exception as e:
        logger.error(f"❌ Nomic failed: {e}")
        logger.info("Falling back to basic embeddings...")

# ============================================================================
# Extraction Logic
# ============================================================================

def extract_with_gliner(text: str) -> List[Dict]:
    """Extract entities using GLiNER"""
    if not models.gliner_ready:
        return []
    
    try:
        entities = models.gliner.predict_entities(text, ENTITY_TYPES, threshold=0.4)
        return [
            {
                "text": ent["text"],
                "type": ent["label"],
                "confidence": float(ent["score"]),
                "start": ent["start"],
                "end": ent["end"],
                "source": "gliner"
            }
            for ent in entities
        ]
    except Exception as e:
        logger.warning(f"GLiNER extraction error: {e}")
        return []

def extract_with_spacy(text: str) -> Tuple[List[Dict], List[str], List[str], List[Dict]]:
    """Extract entities, predicates, noun chunks, AND triples using spaCy"""
    entities = []
    predicates = []
    noun_chunks = []
    triples = []  # Subject-Predicate-Object triples
    
    if not models.spacy_ready:
        return entities, predicates, noun_chunks, triples
    
    try:
        doc = models.spacy(text)
        
        # Named entities
        for ent in doc.ents:
            entities.append({
                "text": ent.text,
                "type": ent.label_.lower(),
                "confidence": 0.8,  # spaCy doesn't give confidence
                "start": ent.start_char,
                "end": ent.end_char,
                "source": "spacy"
            })
        
        # Predicates (verbs) and extract triples via dependency parsing
        for token in doc:
            if token.pos_ == "VERB" and not token.is_stop:
                predicates.append(token.lemma_.lower())
                
                # Extract SPO triple from verb dependencies
                subject = None
                obj = None
                
                for child in token.children:
                    if child.dep_ in ("nsubj", "nsubjpass"):
                        # Get the full subject phrase
                        subject = " ".join([t.text for t in child.subtree])
                    elif child.dep_ in ("dobj", "pobj", "attr", "acomp"):
                        # Get the full object phrase
                        obj = " ".join([t.text for t in child.subtree])
                    elif child.dep_ == "prep":
                        # Handle prepositional objects like "president of America"
                        for prep_child in child.children:
                            if prep_child.dep_ == "pobj":
                                obj = " ".join([t.text for t in prep_child.subtree])
                
                if subject and obj:
                    triples.append({
                        "subject": subject.strip(),
                        "predicate": token.lemma_.lower(),
                        "object": obj.strip(),
                        "confidence": 0.85
                    })
            
            # Handle copula/auxiliary verbs: "X is Y", "X is the Y of Z"
            # These are tagged as AUX, not VERB, but form important relationships
            elif token.pos_ == "AUX" and token.lemma_ in ("be", "have", "do"):
                subject = None
                obj = None
                predicate = token.lemma_
                
                # Look for subject and attribute/complement
                for child in token.children:
                    if child.dep_ in ("nsubj", "nsubjpass"):
                        subject = " ".join([t.text for t in child.subtree])
                    elif child.dep_ in ("attr", "acomp"):
                        # "X is Y" pattern - Y is the attribute
                        obj = " ".join([t.text for t in child.subtree])
                        
                        # Check if the attribute has a prepositional phrase
                        # e.g., "is the president of America" -> predicate becomes "is_president_of"
                        for attr_child in child.children:
                            if attr_child.dep_ == "prep":
                                for prep_child in attr_child.children:
                                    if prep_child.dep_ == "pobj":
                                        # Found "X is Y of Z" pattern
                                        # Create relationship: X -> is_Y_of -> Z
                                        attr_text = child.text.lower()
                                        prep_text = attr_child.text.lower()
                                        pobj_text = " ".join([t.text for t in prep_child.subtree])
                                        
                                        predicate = f"is_{attr_text}_{prep_text}"
                                        obj = pobj_text
                                        break
                
                if subject and obj:
                    triples.append({
                        "subject": subject.strip(),
                        "predicate": predicate,
                        "object": obj.strip(),
                        "confidence": 0.80
                    })
        
        # Noun chunks
        for chunk in doc.noun_chunks:
            if len(chunk.text) > 2:
                noun_chunks.append(chunk.text)
        
    except Exception as e:
        logger.warning(f"spaCy extraction error: {e}")
    
    return entities, predicates, noun_chunks, triples

def merge_entities(gliner_ents: List[Dict], spacy_ents: List[Dict]) -> List[Dict]:
    """Merge entities from both sources, preferring GLiNER for overlaps"""
    merged = []
    seen_spans = set()
    
    # Add GLiNER entities first (higher quality)
    for ent in gliner_ents:
        span = (ent["start"], ent["end"])
        if span not in seen_spans:
            merged.append(ent)
            seen_spans.add(span)
    
    # Add spaCy entities that don't overlap
    for ent in spacy_ents:
        span = (ent["start"], ent["end"])
        overlaps = any(
            not (span[1] <= s[0] or span[0] >= s[1])
            for s in seen_spans
        )
        if not overlaps:
            merged.append(ent)
            seen_spans.add(span)
    
    return merged

# ============================================================================
# Embedding Logic
# ============================================================================

def generate_embeddings(texts: List[str]) -> List[List[float]]:
    """Generate Nomic embeddings, truncated to 256 dims"""
    if not models.nomic_ready or not texts:
        # Return zero embeddings as fallback
        return [[0.0] * EMBEDDING_DIM for _ in texts]
    
    try:
        import torch
        
        # Add search prefix for better retrieval
        prefixed = [f"search_query: {t}" for t in texts]
        
        # Tokenize
        inputs = models.nomic_tokenizer(
            prefixed,
            padding=True,
            truncation=True,
            return_tensors="pt"
        )
        
        # Move to same device as model
        if torch.cuda.is_available():
            inputs = {k: v.cuda() for k, v in inputs.items()}
        
        # Generate embeddings
        with torch.no_grad():
            outputs = models.nomic_model(**inputs)
            # Use mean pooling
            embeddings = outputs.last_hidden_state.mean(dim=1)
            # Normalize
            embeddings = torch.nn.functional.normalize(embeddings, p=2, dim=1)
        
        # Convert to numpy and truncate to 256 dims (Matryoshka property)
        embeddings_np = embeddings.cpu().numpy()
        truncated = embeddings_np[:, :EMBEDDING_DIM]
        
        return truncated.tolist()
    
    except Exception as e:
        logger.error(f"Embedding error: {e}")
        return [[0.0] * EMBEDDING_DIM for _ in texts]

def cosine_similarity(a: List[float], b: List[float]) -> float:
    """Compute cosine similarity between two vectors"""
    a = np.array(a)
    b = np.array(b)
    
    norm_a = np.linalg.norm(a)
    norm_b = np.linalg.norm(b)
    
    if norm_a == 0 or norm_b == 0:
        return 0.0
    
    return float(np.dot(a, b) / (norm_a * norm_b))

# ============================================================================
# FastAPI Application
# ============================================================================

@asynccontextmanager
async def lifespan(app: FastAPI):
    """Load models on startup"""
    logger.info("=" * 60)
    logger.info("ENGRAM ML SERVICE STARTING")
    logger.info("=" * 60)
    
    load_spacy()   # Fast, load first
    load_gliner()  # Medium
    load_nomic()   # Slowest
    
    logger.info("=" * 60)
    logger.info(f"ML Service ready on port {PORT}")
    logger.info(f"  GLiNER: {'✅' if models.gliner_ready else '❌'}")
    logger.info(f"  spaCy:  {'✅' if models.spacy_ready else '❌'}")
    logger.info(f"  Nomic:  {'✅' if models.nomic_ready else '❌'}")
    logger.info("=" * 60)
    
    yield
    
    logger.info("ML Service shutting down")

app = FastAPI(
    title="Engram ML Service",
    description="GLiNER + spaCy + Nomic embeddings",
    version="1.0.0",
    lifespan=lifespan
)

# ============================================================================
# Request/Response Models
# ============================================================================

class ExtractRequest(BaseModel):
    text: str

class Entity(BaseModel):
    text: str
    type: str
    confidence: float
    start: int
    end: int
    source: str

class Triple(BaseModel):
    subject: str
    predicate: str
    object: str
    confidence: float

class ExtractResponse(BaseModel):
    entities: List[Entity]
    predicates: List[str]
    noun_chunks: List[str]
    triples: List[Triple]
    processing_time_ms: int

class EmbedRequest(BaseModel):
    texts: List[str]

class EmbedResponse(BaseModel):
    embeddings: List[List[float]]
    dimensions: int

class CandidateText(BaseModel):
    id: str
    text: str

class SemanticSearchRequest(BaseModel):
    query: str
    candidates: List[CandidateText]
    top_k: int = 5

class SearchResult(BaseModel):
    id: str
    score: float
    text: str

class SemanticSearchResponse(BaseModel):
    results: List[SearchResult]

class HealthResponse(BaseModel):
    status: str
    gliner_ready: bool
    spacy_ready: bool
    nomic_ready: bool

# ============================================================================
# API Endpoints
# ============================================================================

@app.get("/health", response_model=HealthResponse)
async def health():
    """Health check"""
    return HealthResponse(
        status="ok",
        gliner_ready=models.gliner_ready,
        spacy_ready=models.spacy_ready,
        nomic_ready=models.nomic_ready
    )

@app.post("/extract", response_model=ExtractResponse)
async def extract(req: ExtractRequest):
    """Extract entities from text using GLiNER + spaCy"""
    start = time.time()
    
    if not req.text.strip():
        raise HTTPException(400, "Text cannot be empty")
    
    # Run both extractors
    gliner_entities = extract_with_gliner(req.text)
    spacy_entities, predicates, noun_chunks, triples = extract_with_spacy(req.text)
    
    # Merge entities
    merged = merge_entities(gliner_entities, spacy_entities)
    
    processing_time = int((time.time() - start) * 1000)
    
    return ExtractResponse(
        entities=[Entity(**e) for e in merged],
        predicates=list(set(predicates)),
        noun_chunks=noun_chunks,
        triples=[Triple(**t) for t in triples],
        processing_time_ms=processing_time
    )

@app.post("/embed", response_model=EmbedResponse)
async def embed(req: EmbedRequest):
    """Generate Nomic embeddings for texts"""
    if not req.texts:
        raise HTTPException(400, "Texts list cannot be empty")
    
    embeddings = generate_embeddings(req.texts)
    
    return EmbedResponse(
        embeddings=embeddings,
        dimensions=EMBEDDING_DIM
    )

@app.post("/semantic_search", response_model=SemanticSearchResponse)
async def semantic_search(req: SemanticSearchRequest):
    """Find most semantically similar candidates to query"""
    if not req.query.strip():
        raise HTTPException(400, "Query cannot be empty")
    
    if not req.candidates:
        return SemanticSearchResponse(results=[])
    
    # Get query embedding
    query_emb = generate_embeddings([req.query])[0]
    
    # Get candidate embeddings
    candidate_texts = [c.text for c in req.candidates]
    candidate_embs = generate_embeddings(candidate_texts)
    
    # Compute similarities
    scored = []
    for i, (cand, emb) in enumerate(zip(req.candidates, candidate_embs)):
        score = cosine_similarity(query_emb, emb)
        scored.append((score, cand.id, cand.text))
    
    # Sort by score descending
    scored.sort(reverse=True, key=lambda x: x[0])
    
    # Return top_k
    results = [
        SearchResult(id=id, score=score, text=text)
        for score, id, text in scored[:req.top_k]
    ]
    
    return SemanticSearchResponse(results=results)

# ============================================================================
# Main
# ============================================================================

if __name__ == "__main__":
    uvicorn.run(
        "ml:app",
        host=HOST,
        port=PORT,
        reload=False,
        log_level="info"
    )
