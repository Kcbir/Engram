# Contributing to Engram

Thank you for your interest in contributing to Engram! This document provides guidelines for contributing to the project.

## Code of Conduct

Be respectful, inclusive, and constructive. We're building something together.

---

## Getting Started

### 1. Fork and Clone

```bash
git clone https://github.com/YOUR_USERNAME/engram.git
cd engram
```

### 2. Set Up Development Environment

**Rust API:**
```bash
# Install Rust if needed
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Build
cargo build
```

**Python ML Service:**
```bash
python -m venv venv
source venv/bin/activate
pip install -r requirements.txt
```

### 3. Run Tests

```bash
# Rust tests
cargo test

# Python tests
pytest
```

---

## How to Contribute

### Bug Reports

1. Search existing issues first
2. Include:
   - Steps to reproduce
   - Expected vs actual behavior
   - Environment details (OS, versions)
   - Error messages/logs

### Feature Requests

1. Describe the use case
2. Explain why existing features don't solve it
3. Propose a solution (optional)

### Pull Requests

1. Create a feature branch: `git checkout -b feature/my-feature`
2. Make focused, atomic commits
3. Write tests for new functionality
4. Update documentation if needed
5. Submit PR with clear description

---

## Code Style

### Rust

- Follow `rustfmt` formatting
- Use `clippy` for linting
- Prefer explicit types over inference where it aids readability
- Document public APIs with doc comments

```rust
/// Extracts entities from the given text.
///
/// # Arguments
/// * `text` - The input text to process
///
/// # Returns
/// A vector of extracted entities
pub fn extract_entities(text: &str) -> Vec<Entity> {
    // ...
}
```

### Python

- Follow PEP 8
- Use type hints
- Document functions with docstrings

```python
def extract_entities(text: str) -> list[Entity]:
    """Extract named entities from text.
    
    Args:
        text: Input text to process
        
    Returns:
        List of extracted Entity objects
    """
```

---

## Project Structure

```
engram/
├── src/              # Rust API server
│   ├── main.rs       # Entry point
│   ├── config.rs     # Configuration
│   ├── routes.rs     # HTTP routes
│   └── services/     # Business logic
├── core/             # Core graph library
│   └── src/
│       ├── graph.rs  # Graph operations
│       ├── psl.rs    # PSL reasoning
│       └── lib.rs    # Library exports
├── ml.py             # Python ML service
├── requirements.txt  # Python dependencies
└── Cargo.toml        # Rust dependencies
```

---

## Testing

### Unit Tests

Test individual functions in isolation.

```rust
#[test]
fn test_entity_extraction() {
    let result = extract("Apple Inc.");
    assert_eq!(result[0].entity_type, "ORG");
}
```

### Integration Tests

Test API endpoints end-to-end.

```python
def test_store_and_query():
    # Store
    response = client.post("/memory/test/store", json={"text": "..."})
    assert response.status_code == 200
    
    # Query
    response = client.post("/memory/test/query", json={"text": "..."})
    assert len(response.json()["results"]) > 0
```

---

## Documentation

- Update README.md for user-facing changes
- Update FEATURES.md for new capabilities
- Add inline code comments for complex logic
- Include examples in doc comments

---

## Release Process

1. Update version in `Cargo.toml`
2. Update CHANGELOG
3. Create release PR
4. Tag release after merge
5. Publish to crates.io (maintainers)

---

## Getting Help

- Open an issue for questions
- Email: contact@aniate.com
- Read existing documentation first

---

## License

By contributing, you agree that your contributions will be licensed under the Apache License 2.0.

---

**Thank you for contributing to Engram!**
