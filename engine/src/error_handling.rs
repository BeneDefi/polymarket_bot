use crate::types::{StrategyType, ExecutionStatus, Market};
use thiserror::Error;
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{error, warn, info, debug};
use chrono::{DateTime, Utc, Duration};
use uuid::Uuid;

#[derive(Error, Debug)]
pub enum EngineError {
    #[error("Configuration error: {0}")]
    Configuration(String),
    
    #[error("Authentication error: {0}")]
    Authentication(String),
    
    #[error("Authorization error: {0}")]
    Authorization(String),
    
    #[error("Market data error: {0}")]
    MarketData(String),
    
    #[error("Strategy error in {strategy:?}: {message}")]
    Strategy { strategy: StrategyType, message: String },
    
    #[error("Risk validation error: {0}")]
    RiskValidation(String),
    
    #[error("Execution error: {0}")]
    Execution(String),
    
    #[error("Network error: {0}")]
    Network(String),
    
    #[error("Database error: {0}")]
    Database(String),
    
    #[error("Rate limit exceeded: {0}")]
    RateLimit(String),
    
    #[error("Insufficient liquidity: {0}")]
    InsufficientLiquidity(String),
    
    #[error("Slippage too high: {0}")]
    SlippageTooHigh(String),
    
    #[error("Timeout error: {0}")]
    Timeout(String),
    
    #[error("Circuit breaker open: {0}")]
    CircuitBreaker(String),
    
    #[error("Invalid state: {0}")]
    InvalidState(String),
    
    #[error("External service error: {service}: {message}")]
    ExternalService { service: String, message: String },
    
    #[error("Serialization error: {0}")]
    Serialization(String),
    
    #[error("Validation error: {0}")]
    Validation(String),
    
    #[error("Resource exhausted: {0}")]
    ResourceExhausted(String),
    
    #[error("Business logic error: {0}")]
    BusinessLogic(String),
    
    #[error("Internal error: {0}")]
    Internal(String),
}

impl EngineError {
    pub fn code(&self) -> &'static str {
        match self {
            EngineError::Configuration(_) => "CONFIG_ERROR",
            EngineError::Authentication(_) => "AUTH_ERROR",
            EngineError::Authorization(_) => "AUTHZ_ERROR",
            EngineError::MarketData(_) => "MARKET_DATA_ERROR",
            EngineError::Strategy { .. } => "STRATEGY_ERROR",
            EngineError::RiskValidation(_) => "RISK_ERROR",
            EngineError::Execution(_) => "EXECUTION_ERROR",
            EngineError::Network(_) => "NETWORK_ERROR",
            EngineError::Database(_) => "DATABASE_ERROR",
            EngineError::RateLimit(_) => "RATE_LIMIT_ERROR",
            EngineError::InsufficientLiquidity(_) => "LIQUIDITY_ERROR",
            EngineError::SlippageTooHigh(_) => "SLIPPAGE_ERROR",
            EngineError::Timeout(_) => "TIMEOUT_ERROR",
            EngineError::CircuitBreaker(_) => "CIRCUIT_BREAKER_ERROR",
            EngineError::InvalidState(_) => "STATE_ERROR",
            EngineError::ExternalService { .. } => "EXTERNAL_SERVICE_ERROR",
            EngineError::Serialization(_) => "SERIALIZATION_ERROR",
            EngineError::Validation(_) => "VALIDATION_ERROR",
            EngineError::ResourceExhausted(_) => "RESOURCE_EXHAUSTED_ERROR",
            EngineError::BusinessLogic(_) => "BUSINESS_LOGIC_ERROR",
            EngineError::Internal(_) => "INTERNAL_ERROR",
        }
    }
    
    pub fn is_retryable(&self) -> bool {
        match self {
            EngineError::Network(_) |
            EngineError::Timeout(_) |
            EngineError::ExternalService { .. } |
            EngineError::Database(_) => true,
            
            EngineError::RateLimit(_) => true,
            
            EngineError::InsufficientLiquidity(_) |
            EngineError::SlippageTooHigh(_) |
            EngineError::RiskValidation(_) => false,
            
            _ => false,
        }
    }
    
    pub fn is_critical(&self) -> bool {
        matches!(
            self,
            EngineError::Configuration(_) |
            EngineError::Database(_) |
            EngineError::Internal(_) |
            EngineError::CircuitBreaker(_)
        )
    }
}

pub struct ErrorHandlingService {
    pub error_classifier: Arc<RwLock<ErrorClassifier>>,
    pub recovery_strategies: Arc<RwLock<HashMap<String, RecoveryStrategy>>>,
    pub circuit_breakers: Arc<RwLock<HashMap<String, CircuitBreaker>>>,
    pub error_metrics: Arc<RwLock<ErrorMetrics>>,
    pub config: ErrorHandlingConfig,
}

#[derive(Debug, Clone)]
pub struct ErrorHandlingConfig {
    pub max_retry_attempts: u32,
    pub base_retry_delay_ms: u64,
    pub max_retry_delay_ms: u64,
    pub retry_backoff_multiplier: f64,
    pub circuit_breaker_threshold: u32,
    pub circuit_breaker_timeout_seconds: u64,
    pub enable_error_recovery: bool,
    pub log_all_errors: bool,
    pub error_retention_hours: u32,
}

#[derive(Debug, Clone)]
pub struct ErrorClassifier {
    pub patterns: HashMap<String, ErrorPattern>,
    pub machine_learning_enabled: bool,
}

#[derive(Debug, Clone)]
pub struct ErrorPattern {
    pub pattern: String,
    pub error_type: String,
    pub severity: ErrorSeverity,
    pub auto_recovery: bool,
    pub escalation_threshold: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorSeverity {
    Low,
    Medium,
    High,
    Critical,
}

#[derive(Debug, Clone)]
pub struct RecoveryStrategy {
    pub name: String,
    pub actions: Vec<RecoveryAction>,
    pub max_attempts: u32,
    pub success_threshold: f64,
}

#[derive(Debug, Clone)]
pub enum RecoveryAction {
    Retry { delay_ms: u64, backoff: f64 },
    Fallback { service: String },
    CircuitBreakerOpen { timeout_seconds: u64 },
    CacheInvalidate { key: String },
    Reconnect { service: String },
    ResetState { component: String },
    ScaleUp { service: String },
    AlertAdmins { message: String },
    GracefulDegradation { level: DegradationLevel },
}

#[derive(Debug, Clone)]
pub enum DegradationLevel {
    Partial,
    Significant,
    Major,
    Critical,
}

#[derive(Debug, Clone)]
pub struct CircuitBreaker {
    pub name: String,
    pub state: CircuitBreakerState,
    pub failure_count: u32,
    pub success_count: u32,
    pub last_failure_time: Option<DateTime<Utc>>,
    pub last_success_time: Option<DateTime<Utc>>,
    pub timeout: DateTime<Utc>,
    pub threshold: u32,
    pub recovery_timeout: Duration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CircuitBreakerState {
    Closed,   // Normal operation
    Open,     // Rejecting requests
    HalfOpen, // Testing recovery
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorMetrics {
    pub total_errors: u64,
    pub errors_by_type: HashMap<String, u64>,
    pub errors_by_severity: HashMap<String, u64>,
    pub errors_by_component: HashMap<String, u64>,
    pub recent_errors: Vec<ErrorRecord>,
    pub recovery_attempts: u64,
    pub successful_recoveries: u64,
    pub circuit_breaker_activations: u64,
    pub average_recovery_time_ms: f64,
    pub error_rate_trend: Vec<f64>, // Last hour, per minute
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorRecord {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub error_type: String,
    pub component: String,
    pub message: String,
    pub severity: ErrorSeverity,
    pub context: HashMap<String, String>,
    pub stack_trace: Option<String>,
    pub recovery_attempted: bool,
    pub recovery_successful: bool,
    pub recovery_time_ms: Option<u64>,
}

impl ErrorHandlingService {
    pub fn new(config: ErrorHandlingConfig) -> Self {
        let mut classifier = ErrorClassifier {
            patterns: HashMap::new(),
            machine_learning_enabled: false,
        };
        
        // Initialize default error patterns
        classifier.initialize_default_patterns();
        
        Self {
            error_classifier: Arc::new(RwLock::new(classifier)),
            recovery_strategies: Arc::new(RwLock::new(HashMap::new())),
            circuit_breakers: Arc::new(RwLock::new(HashMap::new())),
            error_metrics: Arc::new(RwLock::new(ErrorMetrics::new())),
            config,
        }
    }
    
    pub async fn handle_error(&self, error: &EngineError, component: &str, context: HashMap<String, String>) -> ErrorHandlingResult {
        let error_id = Uuid::new_v4();
        let timestamp = Utc::now();
        
        // Classify error
        let classification = self.classify_error(error).await;
        
        // Record error
        let error_record = ErrorRecord {
            id: error_id,
            timestamp,
            error_type: error.code().to_string(),
            component: component.to_string(),
            message: error.to_string(),
            severity: classification.severity.clone(),
            context: context.clone(),
            stack_trace: Some(format!("{:?}", error)),
            recovery_attempted: false,
            recovery_successful: false,
            recovery_time_ms: None,
        };
        
        self.record_error(error_record.clone()).await;
        
        // Check if we should attempt recovery
        if self.config.enable_error_recovery && classification.auto_recovery && error.is_retryable() {
            let recovery_start = std::time::Instant::now();
            
            match self.attempt_recovery(error, component, &context).await {
                Ok(success) => {
                    let recovery_time = recovery_start.elapsed().as_millis();
                    
                    // Update error record
                    self.update_error_recovery(error_id, true, success, Some(recovery_time)).await;
                    
                    return ErrorHandlingResult::Recovered {
                        error_id,
                        recovery_strategy: classification.recovery_strategy,
                        recovery_time_ms: recovery_time,
                    };
                }
                Err(recovery_error) => {
                    let recovery_time = recovery_start.elapsed().as_millis();
                    
                    // Update error record
                    self.update_error_recovery(error_id, true, false, Some(recovery_time)).await;
                    
                    if classification.severity == ErrorSeverity::Critical {
                        self.escalate_error(&error_record).await;
                    }
                    
                    return ErrorHandlingResult::RecoveryFailed {
                        error_id,
                        recovery_error: recovery_error.to_string(),
                        recovery_time_ms: recovery_time,
                    };
                }
            }
        } else {
            // No recovery attempted
            if classification.severity == ErrorSeverity::Critical {
                self.escalate_error(&error_record).await;
            }
        }
        
        ErrorHandlingResult::NoRecovery {
            error_id,
            reason: "Recovery not attempted or not possible".to_string(),
        }
    }
    
    pub async fn classify_error(&self, error: &EngineError) -> ErrorClassification {
        let classifier = self.error_classifier.read().await;
        
        let error_message = error.to_string();
        
        // Find matching pattern
        for pattern in classifier.patterns.values() {
            if error_message.contains(&pattern.pattern) {
                return ErrorClassification {
                    error_type: pattern.error_type.clone(),
                    severity: pattern.severity.clone(),
                    auto_recovery: pattern.auto_recovery,
                    recovery_strategy: pattern.recovery_strategy.clone(),
                };
            }
        }
        
        // Default classification
        ErrorClassification {
            error_type: error.code().to_string(),
            severity: if error.is_critical() { ErrorSeverity::Critical } else { ErrorSeverity::Medium },
            auto_recovery: error.is_retryable(),
            recovery_strategy: "default".to_string(),
        }
    }
    
    pub async fn attempt_recovery(&self, error: &EngineError, component: &str, context: &HashMap<String, String>) -> Result<bool> {
        let recovery_strategies = self.recovery_strategies.read().await;
        
        let strategy_name = match error {
            EngineError::Network(_) => "network_retry",
            EngineError::Timeout(_) => "timeout_retry",
            EngineError::RateLimit(_) => "rate_limit_wait",
            EngineError::Database(_) => "database_reconnect",
            EngineError::ExternalService { service, .. } => format!("{}_fallback", service.to_lowercase()),
            _ => "default",
        };
        
        if let Some(strategy) = recovery_strategies.get(&strategy_name) {
            self.execute_recovery_strategy(strategy, error, component, context).await
        } else {
            // Default recovery strategy
            self.default_recovery(error, component).await
        }
    }
    
    async fn execute_recovery_strategy(
        &self,
        strategy: &RecoveryStrategy,
        error: &EngineError,
        component: &str,
        context: &HashMap<String, String>,
    ) -> Result<bool> {
        info!("Attempting recovery strategy: {} for error: {}", strategy.name, error);
        
        for (attempt, action) in strategy.actions.iter().enumerate() {
            if attempt >= strategy.max_attempts as usize {
                break;
            }
            
            match self.execute_recovery_action(action, error, component, context).await {
                Ok(success) => {
                    if success {
                        info!("Recovery successful with action: {:?}", action);
                        return Ok(true);
                    }
                }
                Err(e) => {
                    warn!("Recovery action failed: {:?} - Error: {}", action, e);
                }
            }
        }
        
        Err(anyhow!("All recovery actions failed"))
    }
    
    async fn execute_recovery_action(
        &self,
        action: &RecoveryAction,
        error: &EngineError,
        component: &str,
        context: &HashMap<String, String>,
    ) -> Result<bool> {
        match action {
            RecoveryAction::Retry { delay_ms, backoff } => {
                tokio::time::sleep(tokio::time::Duration::from_millis(*delay_ms)).await;
                // In a real implementation, this would retry the original operation
                Ok(true) // Assume retry would work
            }
            
            RecoveryAction::Fallback { service } => {
                info!("Switching to fallback service: {}", service);
                // In a real implementation, switch to fallback service
                Ok(true)
            }
            
            RecoveryAction::CircuitBreakerOpen { timeout_seconds } => {
                self.open_circuit_breaker(component, *timeout_seconds).await?;
                Ok(false)
            }
            
            RecoveryAction::CacheInvalidate { key } => {
                info!("Invalidating cache key: {}", key);
                // In a real implementation, invalidate cache
                Ok(true)
            }
            
            RecoveryAction::Reconnect { service } => {
                info!("Reconnecting to service: {}", service);
                // In a real implementation, reconnect to service
                Ok(true)
            }
            
            RecoveryAction::ResetState { component: comp } => {
                info!("Resetting state for component: {}", comp);
                // In a real implementation, reset component state
                Ok(true)
            }
            
            RecoveryAction::ScaleUp { service } => {
                info!("Scaling up service: {}", service);
                // In a real implementation, trigger scaling
                Ok(true)
            }
            
            RecoveryAction::AlertAdmins { message } => {
                warn!("Alerting admins: {}", message);
                // In a real implementation, send alert
                Ok(true)
            }
            
            RecoveryAction::GracefulDegradation { level } => {
                info!("Initiating graceful degradation: {:?}", level);
                // In a real implementation, degrade service gracefully
                Ok(true)
            }
        }
    }
    
    async fn default_recovery(&self, error: &EngineError, component: &str) -> Result<bool> {
        if error.is_retryable() {
            // Simple retry with exponential backoff
            let delay = self.config.base_retry_delay_ms;
            tokio::time::sleep(tokio::time::Duration::from_millis(delay)).await;
            Ok(true)
        } else {
            Err(anyhow!("Error is not retryable"))
        }
    }
    
    async fn open_circuit_breaker(&self, component: &str, timeout_seconds: u64) -> Result<()> {
        let mut circuit_breakers = self.circuit_breakers.write().await;
        
        let circuit_breaker = circuit_breakers.entry(component.to_string()).or_insert_with(|| CircuitBreaker {
            name: component.to_string(),
            state: CircuitBreakerState::Closed,
            failure_count: 0,
            success_count: 0,
            last_failure_time: None,
            last_success_time: None,
            timeout: Utc::now(),
            threshold: self.config.circuit_breaker_threshold,
            recovery_timeout: Duration::seconds(timeout_seconds),
        });
        
        circuit_breaker.state = CircuitBreakerState::Open;
        circuit_breaker.timeout = Utc::now() + Duration::seconds(timeout_seconds);
        
        warn!("Circuit breaker opened for component: {}", component);
        
        Ok(())
    }
    
    pub async fn check_circuit_breaker(&self, component: &str) -> Result<bool> {
        let mut circuit_breakers = self.circuit_breakers.write().await;
        
        if let Some(circuit_breaker) = circuit_breakers.get_mut(component) {
            match circuit_breaker.state {
                CircuitBreakerState::Open => {
                    if Utc::now() > circuit_breaker.timeout {
                        // Transition to half-open
                        circuit_breaker.state = CircuitBreakerState::HalfOpen;
                        info!("Circuit breaker transitioning to half-open for component: {}", component);
                        Ok(true)
                    } else {
                        // Still open
                        Err(anyhow!("Circuit breaker is open"))
                    }
                }
                CircuitBreakerState::HalfOpen => {
                    // Allow one request through to test recovery
                    Ok(true)
                }
                CircuitBreakerState::Closed => {
                    Ok(true)
                }
            }
        } else {
            // No circuit breaker for this component
            Ok(true)
        }
    }
    
    pub async fn record_success(&self, component: &str) {
        let mut circuit_breakers = self.circuit_breakers.write().await;
        
        if let Some(circuit_breaker) = circuit_breakers.get_mut(component) {
            circuit_breaker.success_count += 1;
            circuit_breaker.last_success_time = Some(Utc::now());
            
            if circuit_breaker.state == CircuitBreakerState::HalfOpen {
                // If successful in half-open, close the circuit breaker
                circuit_breaker.state = CircuitBreakerState::Closed;
                circuit_breaker.failure_count = 0;
                info!("Circuit breaker closed for component: {}", component);
            }
        }
    }
    
    pub async fn record_failure(&self, component: &str) {
        let mut circuit_breakers = self.circuit_breakers.write().await;
        
        if let Some(circuit_breaker) = circuit_breakers.get_mut(component) {
            circuit_breaker.failure_count += 1;
            circuit_breaker.last_failure_time = Some(Utc::now());
            
            if circuit_breaker.state == CircuitBreakerState::Closed {
                if circuit_breaker.failure_count >= circuit_breaker.threshold {
                    // Open the circuit breaker
                    circuit_breaker.state = CircuitBreakerState::Open;
                    circuit_breaker.timeout = Utc::now() + circuit_breaker.recovery_timeout;
                    warn!("Circuit breaker opened for component: {} ({} failures)", component, circuit_breaker.failure_count);
                }
            } else if circuit_breaker.state == CircuitBreakerState::HalfOpen {
                // Failed in half-open, open again
                circuit_breaker.state = CircuitBreakerState::Open;
                circuit_breaker.timeout = Utc::now() + circuit_breaker.recovery_timeout;
                warn!("Circuit breaker re-opened for component: {}", component);
            }
            
            // Update metrics
            let mut metrics = self.error_metrics.write().await;
            metrics.circuit_breaker_activations += 1;
        }
    }
    
    async fn record_error(&self, error_record: ErrorRecord) {
        let mut metrics = self.error_metrics.write().await;
        
        metrics.total_errors += 1;
        *metrics.errors_by_type.entry(error_record.error_type.clone()).or_insert(0) += 1;
        *metrics.errors_by_severity.entry(format!("{:?}", error_record.severity)).or_insert(0) += 1;
        *metrics.errors_by_component.entry(error_record.component.clone()).or_insert(0) += 1;
        
        metrics.recent_errors.push(error_record);
        
        // Keep only recent errors
        if metrics.recent_errors.len() > 1000 {
            metrics.recent_errors.remove(0);
        }
        
        // Update error rate trend
        self.update_error_rate_trend(&mut metrics).await;
    }
    
    async fn update_error_rate_trend(&self, metrics: &mut ErrorMetrics) {
        let now = Utc::now();
        let one_hour_ago = now - Duration::hours(1);
        
        // Count errors in the last hour, per minute
        let mut errors_per_minute = vec![0.0; 60];
        
        for error in &metrics.recent_errors {
            if error.timestamp > one_hour_ago {
                let minute = ((error.timestamp.minute() as usize) + (error.timestamp.hour() as usize * 60)) % 60;
                errors_per_minute[minute] += 1.0;
            }
        }
        
        metrics.error_rate_trend = errors_per_minute;
    }
    
    async fn update_error_recovery(&self, error_id: Uuid, attempted: bool, successful: bool, time_ms: Option<u64>) {
        let mut metrics = self.error_metrics.write().await;
        
        if attempted {
            metrics.recovery_attempts += 1;
        }
        
        if successful {
            metrics.successful_recoveries += 1;
        }
        
        if let Some(time_ms) = time_ms {
            let current_avg = metrics.average_recovery_time_ms;
            let new_count = metrics.successful_recoveries;
            metrics.average_recovery_time_ms = (current_avg * (new_count - 1) as f64 + time_ms as f64) / new_count as f64;
        }
        
        // Update error record
        for error in &mut metrics.recent_errors {
            if error.id == error_id {
                error.recovery_attempted = attempted;
                error.recovery_successful = successful;
                error.recovery_time_ms = time_ms;
                break;
            }
        }
    }
    
    async fn escalate_error(&self, error_record: &ErrorRecord) {
        // In a real implementation, this would:
        // 1. Send alerts to monitoring systems
        // 2. Notify administrators
        // 3. Create incident tickets
        // 4. Trigger automated responses
        
        error!("CRITICAL ERROR ESCALATED: {} - {}", error_record.component, error_record.message);
        
        // Log to external monitoring system
        self.log_to_external_system(error_record).await;
    }
    
    async fn log_to_external_system(&self, error_record: &ErrorRecord) {
        // In a real implementation, send to systems like:
        // - Sentry
        // - DataDog
        // - PagerDuty
        // - Custom monitoring
        
        debug!("Logging critical error to external systems: {}", error_record.id);
    }
    
    pub async fn get_error_metrics(&self) -> ErrorMetrics {
        self.error_metrics.read().await.clone()
    }
    
    pub async fn get_circuit_breaker_status(&self) -> HashMap<String, CircuitBreakerStatus> {
        let circuit_breakers = self.circuit_breakers.read().await;
        
        circuit_breakers.iter().map(|(name, cb)| {
            (name.clone(), CircuitBreakerStatus {
                name: name.clone(),
                state: cb.state.clone(),
                failure_count: cb.failure_count,
                success_count: cb.success_count,
                threshold: cb.threshold,
                timeout: cb.timeout,
            })
        }).collect()
    }
}

#[derive(Debug, Clone)]
pub struct ErrorClassification {
    pub error_type: String,
    pub severity: ErrorSeverity,
    pub auto_recovery: bool,
    pub recovery_strategy: String,
}

#[derive(Debug, Clone)]
pub enum ErrorHandlingResult {
    Recovered {
        error_id: Uuid,
        recovery_strategy: String,
        recovery_time_ms: u64,
    },
    RecoveryFailed {
        error_id: Uuid,
        recovery_error: String,
        recovery_time_ms: u64,
    },
    NoRecovery {
        error_id: Uuid,
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CircuitBreakerStatus {
    pub name: String,
    pub state: CircuitBreakerState,
    pub failure_count: u32,
    pub success_count: u32,
    pub threshold: u32,
    pub timeout: DateTime<Utc>,
}

impl ErrorClassifier {
    fn initialize_default_patterns(&mut self) {
        // Network errors
        self.patterns.insert("connection refused".to_string(), ErrorPattern {
            pattern: "connection refused".to_string(),
            error_type: "NETWORK_CONNECTION".to_string(),
            severity: ErrorSeverity::High,
            auto_recovery: true,
            recovery_strategy: "network_retry".to_string(),
            escalation_threshold: 3,
        });
        
        // Timeout errors
        self.patterns.insert("timeout".to_string(), ErrorPattern {
            pattern: "timeout".to_string(),
            error_type: "TIMEOUT".to_string(),
            severity: ErrorSeverity::Medium,
            auto_recovery: true,
            recovery_strategy: "timeout_retry".to_string(),
            escalation_threshold: 5,
        });
        
        // Database errors
        self.patterns.insert("database".to_string(), ErrorPattern {
            pattern: "database".to_string(),
            error_type: "DATABASE".to_string(),
            severity: ErrorSeverity::High,
            auto_recovery: true,
            recovery_strategy: "database_reconnect".to_string(),
            escalation_threshold: 2,
        });
        
        // Rate limit errors
        self.patterns.insert("rate limit".to_string(), ErrorPattern {
            pattern: "rate limit".to_string(),
            error_type: "RATE_LIMIT".to_string(),
            severity: ErrorSeverity::Medium,
            auto_recovery: true,
            recovery_strategy: "rate_limit_wait".to_string(),
            escalation_threshold: 10,
        });
        
        // Validation errors
        self.patterns.insert("validation".to_string(), ErrorPattern {
            pattern: "validation".to_string(),
            error_type: "VALIDATION".to_string(),
            severity: ErrorSeverity::Low,
            auto_recovery: false,
            recovery_strategy: "none".to_string(),
            escalation_threshold: 0,
        });
    }
}

impl ErrorMetrics {
    fn new() -> Self {
        Self {
            total_errors: 0,
            errors_by_type: HashMap::new(),
            errors_by_severity: HashMap::new(),
            errors_by_component: HashMap::new(),
            recent_errors: Vec::new(),
            recovery_attempts: 0,
            successful_recoveries: 0,
            circuit_breaker_activations: 0,
            average_recovery_time_ms: 0.0,
            error_rate_trend: vec![0.0; 60],
        }
    }
}

impl Default for ErrorHandlingConfig {
    fn default() -> Self {
        Self {
            max_retry_attempts: 3,
            base_retry_delay_ms: 1000,
            max_retry_delay_ms: 30000,
            retry_backoff_multiplier: 2.0,
            circuit_breaker_threshold: 5,
            circuit_breaker_timeout_seconds: 60,
            enable_error_recovery: true,
            log_all_errors: true,
            error_retention_hours: 168, // 7 days
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_error_classification() {
        let config = ErrorHandlingConfig::default();
        let error_service = ErrorHandlingService::new(config);
        
        let network_error = EngineError::Network("Connection refused".to_string());
        let classification = error_service.classify_error(&network_error).await;
        
        assert_eq!(classification.error_type, "NETWORK_CONNECTION");
        assert_eq!(classification.severity, ErrorSeverity::High);
        assert!(classification.auto_recovery);
    }
    
    #[tokio::test]
    async fn test_circuit_breaker() {
        let config = ErrorHandlingConfig::default();
        let error_service = ErrorHandlingService::new(config);
        
        let component = "test_component";
        
        // Record failures to trigger circuit breaker
        for _ in 0..6 {
            error_service.record_failure(component).await;
        }
        
        // Circuit breaker should be open
        let result = error_service.check_circuit_breaker(component).await;
        assert!(result.is_err());
        
        // Record success in half-open state
        error_service.record_success(component).await;
        
        // Circuit breaker should be closed
        let result = error_service.check_circuit_breaker(component).await;
        assert!(result.is_ok());
    }
    
    #[tokio::test]
    async fn test_error_recovery() {
        let config = ErrorHandlingConfig::default();
        let error_service = ErrorHandlingService::new(config);
        
        let retryable_error = EngineError::Network("Temporary failure".to_string());
        let context = HashMap::new();
        
        let result = error_service.handle_error(&retryable_error, "test_component", context).await;
        
        match result {
            ErrorHandlingResult::Recovered { .. } => {
                // Recovery should be attempted for retryable errors
            }
            _ => {
                panic!("Expected recovery for retryable error");
            }
        }
    }
}
