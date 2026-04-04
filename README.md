# Engram

**Memory Infrastructure for AI Systems**

Created by [Kabir Murjani](https://github.com/kabirmurjani) at [Aniate Labs](https://aniate.com) accessible by pip install aniate.

---

## What is Engram?

Engram provides **persistent, structured memory** for AI applications. It extracts entities and relationships from conversations, stores them in a knowledge graph, and enables semantic retrieval—giving your AI context that persists across sessions.

### The Problem

LLMs are stateless. Every conversation starts fresh. Your AI can't remember:
- What users told it yesterday
- Relationships between entities it has seen
- Context that would make responses more relevant

### The Solution

Engram adds a **memory layer** between your application and LLM:

```
┌─────────────────────────────────────────────────────────────────┐
│                     YOUR LLM APPLICATION                        │
│                    (Claude, GPT, Llama, etc.)                   │
└────────────────────────────┬────────────────────────────────────┘
                             │
                             ▼
┌─────────────────────────────────────────────────────────────────┐
│                        ENGRAM API                               │
│                                                                 │
│  ┌─────────────┐    ┌─────────────┐    ┌─────────────┐         │
│  │   Ingest    │───▶│   Extract   │───▶│    Store    │         │
│  │   Text      │    │   Entities  │    │   Graph     │         │
│  └─────────────┘    └─────────────┘    └─────────────┘         │
│                                              │                  │
│  ┌─────────────┐    ┌─────────────┐         │                  │
│  │   Return    │◀───│   Search    │◀────────┘                  │
│  │   Context   │    │   Semantic  │                            │
│  └─────────────┘    └─────────────┘                            │
└─────────────────────────────────────────────────────────────────┘
```

---

## Quick Start

### 1. Clone and Setup

```bash
git clone https://github.com/aniate-labs/engram.git
cd engram

# Copy environment config
cp .env.example .env
```

### 2. Start ML Service (Python)

```bash
# Create virtual environment
python -m venv venv
source venv/bin/activate

# Install dependencies
pip install -r requirements.txt

# Start ML service (port 8081)
python ml.py
```

### 3. Start API Server (Rust)

```bash
# Build and run
cargo run --release
```

The API server starts on `http://localhost:8080`.

### 4. Use the API

**Store Knowledge:**
```bash
curl -X POST http://localhost:8080/memory/my_memory/store \
  -H "Content-Type: application/json" \
  -d '{"text": "Apple was founded by Steve Jobs in 1976"}'
```

**Query Knowledge:**
```bash
curl -X POST http://localhost:8080/memory/my_memory/query \
  -H "Content-Type: application/json" \
  -d '{"text": "Tell me about Apple", "top_k": 5}'
```

---

## API Reference

### Memory Endpoints (Persistent Storage)

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/memory` | POST | Create a new memory |
| `/memory` | GET | List all memories |
| `/memory/{name}/store` | POST | Store text (extracts entities) |
| `/memory/{name}/query` | POST | Semantic search |
| `/memory/{name}/graph` | GET | Get full knowledge graph |

### Session Endpoints (Ephemeral)

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/session` | POST | Create session (optionally from memory) |
| `/session` | GET | List active sessions |
| `/session/{id}/ingest` | POST | Add entities/facts to session |
| `/session/{id}/query` | POST | Query session graph |
| `/session/{id}/graph` | GET | Get session graph |

---

## Architecture

### Components

1. **API Server (Rust + Axum)** - Port 8080
   - HTTP REST API
   - Graph operations
   - Redis persistence

2. **ML Service (Python + FastAPI)** - Port 8081
   - GLiNER: Named entity extraction
   - spaCy: Linguistic analysis
   - Nomic: 256-dim semantic embeddings

3. **Core Library (Rust)**
   - Knowledge graph (petgraph)
   - PSL-based reasoning engine
   - WASM compilation support

### Data Flow

```
User Text → ML Service (extract entities) → Graph Storage → Semantic Index
                                                    ↓
Query Text → ML Service (embed query) → Semantic Search → Relevant Entities
```

---

## Configuration

| Variable | Default | Description |
|----------|---------|-------------|
| `ENGRAM_HOST` | `0.0.0.0` | API server host |
| `PORT` | `8080` | API server port |
| `REDIS_URL` | - | Redis connection URL |
| `REDIS_TOKEN` | - | Redis auth token (Upstash) |
| `ML_SERVICE_URL` | `localhost:8081` | ML service endpoint |
| `MAX_NODES_PER_SESSION` | `1000` | Graph size limit |
| `CONSISTENCY_THRESHOLD` | `0.6` | Fact confidence threshold |

---

## Use Cases

- **Conversational AI**: Give chatbots persistent memory
- **Research Assistants**: Build knowledge bases from papers
- **Customer Support**: Remember customer context
- **Educational Tools**: Track learning progress
- **Legal/Medical**: Structured case information

See [FEATURES.md](FEATURES.md) for detailed capabilities.

---

## License

Apache License 2.0 - See [LICENSE](LICENSE) for details.

**You can:**
- Use commercially
- Modify and distribute
- Use patent claims

**You must:**
- Include license and copyright notice
- State changes made

---

## Support & Contact

- **Issues**: [GitHub Issues](https://github.com/aniate-labs/engram/issues)
- **Email**: contact@aniate.com
- **Website**: [aniate.com](https://aniate.com)

---

**Built with ❤️ by Aniate Labs**
