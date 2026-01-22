# Engram Features

## Core Capabilities

### 🧠 Entity Extraction

Engram automatically extracts named entities from text using GLiNER:

- **People**: Names, titles, roles
- **Organizations**: Companies, institutions
- **Locations**: Places, addresses, regions
- **Dates/Times**: Temporal references
- **Products**: Software, hardware, services
- **Concepts**: Abstract ideas, topics

```json
Input: "Steve Jobs founded Apple Computer in Cupertino in 1976"

Output:
{
  "entities": [
    {"text": "Steve Jobs", "type": "PERSON"},
    {"text": "Apple Computer", "type": "ORG"},
    {"text": "Cupertino", "type": "GPE"},
    {"text": "1976", "type": "DATE"}
  ]
}
```

### 🔗 Relationship Extraction

Identifies connections between entities:

- Subject-Predicate-Object triples
- Temporal relationships
- Causal connections
- Hierarchical structures

```json
{
  "facts": [
    {"subject": "Steve Jobs", "predicate": "founded", "object": "Apple"},
    {"subject": "Apple", "predicate": "located_in", "object": "Cupertino"}
  ]
}
```

### 📊 Knowledge Graph

Stores entities and relationships as a graph:

- **Nodes**: Entities with types and embeddings
- **Edges**: Labeled relationships
- **Properties**: Metadata, timestamps, confidence

### 🔍 Semantic Search

Find relevant information using meaning, not just keywords:

- 256-dimensional Nomic embeddings
- Cosine similarity ranking
- Configurable `top_k` results

```bash
Query: "tech companies in California"
→ Returns: Apple, Google, Meta (even if "California" not explicitly stored)
```

### 🧩 Multi-hop Reasoning

Traverse the graph to find indirect connections:

```
Query: "Who worked at companies Steve Jobs founded?"

Graph traversal:
Steve Jobs → founded → Apple → employee → Tim Cook
Steve Jobs → founded → NeXT → acquired_by → Apple
```

---

## Architecture Features

### ⚡ Performance

- **Rust API**: Zero-cost abstractions, memory safety
- **Async I/O**: Tokio runtime for concurrent requests
- **Compression**: gzip response compression
- **Connection pooling**: Efficient Redis connections

### 🔒 Reliability

- **Circuit breakers**: Prevent cascade failures
- **Rate limiting**: Protect against abuse
- **Graceful shutdown**: Clean connection handling
- **Health checks**: `/health` endpoint for monitoring

### 📦 Deployment

- **Docker ready**: Containerized deployment
- **Serverless Redis**: Upstash REST API support
- **Environment config**: `.env` based configuration
- **Minimal dependencies**: No heavy ML in Rust

---

## ML Service Features

### GLiNER (Entity Extraction)

- Pre-trained NER model
- 14+ entity types
- Fast CPU inference
- ~100ms per request

### spaCy (Linguistic Analysis)

- Dependency parsing
- Part-of-speech tagging
- Sentence segmentation
- Coreference resolution

### Nomic Embeddings

- 256-dimensional vectors
- Semantic similarity
- Optimized for retrieval
- ~50ms per embedding

---

## API Design

### RESTful

- Standard HTTP methods
- JSON request/response
- Meaningful status codes
- Clear error messages

### Stateless

- No server-side sessions (use Redis)
- Horizontal scaling ready
- Load balancer friendly

### Versioned

- `/v1/` prefix for stability
- Backward compatible changes
- Deprecation notices

---

## Integration Patterns

### Direct API

```python
import requests

# Store knowledge
requests.post("http://localhost:8080/memory/research/store", 
    json={"text": "Quantum computing uses qubits"})

# Query knowledge  
results = requests.post("http://localhost:8080/memory/research/query",
    json={"text": "quantum", "top_k": 5}).json()
```

### With LLM Context

```python
# Get relevant context for LLM
context = engram.query(user_question)

# Inject into prompt
prompt = f"""Context from memory:
{context}

User question: {user_question}"""

response = llm.generate(prompt)
```

### Event-Driven

```python
# Store after each message
@on_message
def handle(msg):
    engram.store(msg.content)
    
# Query before response
@before_response  
def enrich(query):
    return engram.query(query)
```

---

## Roadmap

- [ ] Vector database integration (Pinecone, Qdrant)
- [ ] GraphQL API
- [ ] Streaming ingestion
- [ ] Multi-tenant support
- [ ] Webhooks for graph changes
- [ ] Browser SDK
