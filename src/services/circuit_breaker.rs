//! Circuit breaker implementation for external services
//! 
//! Prevents cascading failures by failing fast when external services are down

use std::sync::Arc;
use tokio::sync::RwLock;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
pub enum CircuitState {
    Closed,      // Normal operation
    Open,        // Failing fast
    HalfOpen,    // Testing if service recovered
}

pub struct CircuitBreaker {
    state: Arc<RwLock<CircuitBreakerState>>,
    failure_threshold: u32,
    success_threshold: u32,
    timeout: Duration,
}

struct CircuitBreakerState {
    state: CircuitState,
    failures: u32,
    successes: u32,
    last_failure_time: Option<Instant>,
}

impl CircuitBreaker {
    /// Create a new circuit breaker
    /// 
    /// - failure_threshold: Number of failures before opening
    /// - success_threshold: Number of successes in half-open before closing
    /// - timeout: How long to wait in open state before trying half-open
    pub fn new(failure_threshold: u32, success_threshold: u32, timeout: Duration) -> Self {
        Self {
            state: Arc::new(RwLock::new(CircuitBreakerState {
                state: CircuitState::Closed,
                failures: 0,
                successes: 0,
                last_failure_time: None,
            })),
            failure_threshold,
            success_threshold,
            timeout,
        }
    }

    /// Check if request should be allowed
    pub async fn is_call_permitted(&self) -> bool {
        let mut state = self.state.write().await;
        
        match state.state {
            CircuitState::Closed => true,
            CircuitState::Open => {
                // Check if timeout has elapsed
                if let Some(last_failure) = state.last_failure_time {
                    if last_failure.elapsed() >= self.timeout {
                        tracing::info!("Circuit breaker transitioning to HalfOpen");
                        state.state = CircuitState::HalfOpen;
                        state.successes = 0;
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            CircuitState::HalfOpen => true,
        }
    }

    /// Record a successful call
    pub async fn record_success(&self) {
        let mut state = self.state.write().await;
        
        match state.state {
            CircuitState::HalfOpen => {
                state.successes += 1;
                if state.successes >= self.success_threshold {
                    tracing::info!("Circuit breaker closing after {} successes", state.successes);
                    state.state = CircuitState::Closed;
                    state.failures = 0;
                    state.successes = 0;
                    state.last_failure_time = None;
                }
            }
            CircuitState::Closed => {
                state.failures = 0;
            }
            _ => {}
        }
    }

    /// Record a failed call
    pub async fn record_failure(&self) {
        let mut state = self.state.write().await;
        
        match state.state {
            CircuitState::Closed => {
                state.failures += 1;
                if state.failures >= self.failure_threshold {
                    tracing::warn!("Circuit breaker opening after {} failures", state.failures);
                    state.state = CircuitState::Open;
                    state.last_failure_time = Some(Instant::now());
                }
            }
            CircuitState::HalfOpen => {
                tracing::warn!("Circuit breaker reopening after failure in HalfOpen state");
                state.state = CircuitState::Open;
                state.last_failure_time = Some(Instant::now());
                state.successes = 0;
            }
            _ => {}
        }
    }

    /// Get current state for monitoring
    pub async fn get_state(&self) -> CircuitState {
        self.state.read().await.state.clone()
    }

    /// Execute a call with circuit breaker protection
    pub async fn call<F, T, E>(&self, f: F) -> Result<T, String>
    where
        F: std::future::Future<Output = Result<T, E>>,
        E: std::fmt::Display,
    {
        if !self.is_call_permitted().await {
            return Err("Circuit breaker is OPEN - service unavailable".to_string());
        }

        match f.await {
            Ok(result) => {
                self.record_success().await;
                Ok(result)
            }
            Err(e) => {
                self.record_failure().await;
                Err(format!("Call failed: {}", e))
            }
        }
    }
}

impl Default for CircuitBreaker {
    fn default() -> Self {
        Self::new(5, 2, Duration::from_secs(30))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_circuit_breaker_opens_after_failures() {
        let cb = CircuitBreaker::new(3, 2, Duration::from_secs(1));
        
        // Initially closed
        assert_eq!(cb.get_state().await, CircuitState::Closed);
        
        // Record failures
        cb.record_failure().await;
        cb.record_failure().await;
        assert_eq!(cb.get_state().await, CircuitState::Closed);
        
        cb.record_failure().await;
        assert_eq!(cb.get_state().await, CircuitState::Open);
    }

    #[tokio::test]
    async fn test_circuit_breaker_half_open() {
        let cb = CircuitBreaker::new(2, 2, Duration::from_millis(100));
        
        // Open the circuit
        cb.record_failure().await;
        cb.record_failure().await;
        assert_eq!(cb.get_state().await, CircuitState::Open);
        
        // Wait for timeout
        tokio::time::sleep(Duration::from_millis(150)).await;
        
        // Should transition to half-open
        assert!(cb.is_call_permitted().await);
        assert_eq!(cb.get_state().await, CircuitState::HalfOpen);
    }
}
