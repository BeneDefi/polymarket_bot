use crate::types::{StrategyType, ExecutionStatus, Market};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc, Duration};
use std::collections::HashMap;
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{info, warn, error, debug};
use anyhow::Result;
use uuid::Uuid;

pub struct AuditService {
    pub audit_log: Arc<RwLock<Vec<AuditEntry>>>,
    pub config: AuditConfig,
    pub retention_policy: RetentionPolicy,
}

#[derive(Debug, Clone)]
pub struct AuditConfig {
    pub log_all_requests: bool,
    pub log_sensitive_operations: bool,
    pub log_failed_authentications: bool,
    pub log_trades: bool,
    pub log_risk_violations: bool,
    pub log_system_events: bool,
    pub enable_compliance_mode: bool,
    pub audit_file_path: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RetentionPolicy {
    pub retention_days: u32,
    pub max_entries: usize,
    pub archive_old_entries: bool,
    pub compression_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub event_type: AuditEventType,
    pub severity: AuditSeverity,
    pub user_id: Option<String>,
    pub session_id: Option<String>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub resource: Option<String>,
    pub action: String,
    pub details: AuditDetails,
    pub success: bool,
    pub error_message: Option<String>,
    pub execution_time_ms: Option<u64>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuditEventType {
    Authentication,
    Authorization,
    TradeExecution,
    RiskValidation,
    SystemEvent,
    ConfigurationChange,
    DataAccess,
    SecurityEvent,
    ComplianceViolation,
    PerformanceIssue,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuditDetails {
    Authentication {
        method: String,
        api_key_id: Option<String>,
        permissions_granted: Vec<String>,
    },
    TradeExecution {
        strategy: StrategyType,
        market_id: String,
        profit_pct: f64,
        cost: f64,
        execution_time_ms: u64,
        gas_used: Option<u64>,
        transaction_hash: Option<String>,
    },
    RiskValidation {
        violation_type: String,
        limit_type: String,
        current_value: f64,
        limit_value: f64,
        strategy: Option<StrategyType>,
    },
    SystemEvent {
        component: String,
        event: String,
        metrics: HashMap<String, f64>,
    },
    ConfigurationChange {
        parameter: String,
        old_value: String,
        new_value: String,
        changed_by: String,
    },
    DataAccess {
        resource_type: String,
        resource_id: String,
        operation: String,
        records_affected: Option<u64>,
    },
    SecurityEvent {
        event_type: String,
        threat_level: String,
        source_ip: Option<String>,
        blocked: bool,
    },
    ComplianceViolation {
        regulation: String,
        violation_type: String,
        description: String,
        remediation_required: bool,
    },
    PerformanceIssue {
        metric_name: String,
        threshold: f64,
        actual_value: f64,
        duration_ms: u64,
    },
    Generic {
        category: String,
        description: String,
        data: HashMap<String, String>,
    },
}

impl AuditService {
    pub fn new(config: AuditConfig, retention_policy: RetentionPolicy) -> Self {
        Self {
            audit_log: Arc::new(RwLock::new(Vec::new())),
            config,
            retention_policy,
        }
    }
    
    pub async fn log_authentication(
        &self,
        user_id: &str,
        session_id: &str,
        ip_address: &str,
        user_agent: &str,
        method: &str,
        api_key_id: Option<String>,
        permissions: Vec<String>,
        success: bool,
        error_message: Option<String>,
    ) -> Result<()> {
        if !self.config.log_failed_authentications && !success {
            return Ok(());
        }
        
        let entry = AuditEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: AuditEventType::Authentication,
            severity: if success { AuditSeverity::Info } else { AuditSeverity::Warning },
            user_id: Some(user_id.to_string()),
            session_id: Some(session_id.to_string()),
            ip_address: Some(ip_address.to_string()),
            user_agent: Some(user_agent.to_string()),
            resource: None,
            action: if success { "AUTHENTICATION_SUCCESS" } else { "AUTHENTICATION_FAILED" }.to_string(),
            details: AuditDetails::Authentication {
                method: method.to_string(),
                api_key_id,
                permissions_granted: permissions,
            },
            success,
            error_message,
            execution_time_ms: None,
            metadata: HashMap::new(),
        };
        
        self.add_entry(entry).await
    }
    
    pub async fn log_trade_execution(
        &self,
        user_id: &str,
        session_id: &str,
        strategy: StrategyType,
        market_id: &str,
        profit_pct: f64,
        cost: f64,
        execution_time_ms: u64,
        gas_used: Option<u64>,
        tx_hash: Option<String>,
        success: bool,
        error_message: Option<String>,
    ) -> Result<()> {
        if !self.config.log_trades {
            return Ok(());
        }
        
        let entry = AuditEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: AuditEventType::TradeExecution,
            severity: if success { AuditSeverity::Info } else { AuditSeverity::Error },
            user_id: Some(user_id.to_string()),
            session_id: Some(session_id.to_string()),
            ip_address: None,
            user_agent: None,
            resource: Some(market_id.to_string()),
            action: if success { "TRADE_EXECUTED" } else { "TRADE_FAILED" }.to_string(),
            details: AuditDetails::TradeExecution {
                strategy,
                market_id: market_id.to_string(),
                profit_pct,
                cost,
                execution_time_ms,
                gas_used,
                transaction_hash: tx_hash,
            },
            success,
            error_message,
            execution_time_ms: Some(execution_time_ms),
            metadata: HashMap::new(),
        };
        
        self.add_entry(entry).await
    }
    
    pub async fn log_risk_violation(
        &self,
        user_id: &str,
        session_id: &str,
        violation_type: &str,
        limit_type: &str,
        current_value: f64,
        limit_value: f64,
        strategy: Option<StrategyType>,
        blocked: bool,
    ) -> Result<()> {
        if !self.config.log_risk_violations {
            return Ok(());
        }
        
        let entry = AuditEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: AuditEventType::RiskValidation,
            severity: if blocked { AuditSeverity::Critical } else { AuditSeverity::Warning },
            user_id: Some(user_id.to_string()),
            session_id: Some(session_id.to_string()),
            ip_address: None,
            user_agent: None,
            resource: None,
            action: format!("RISK_VIOLATION_{}", if blocked { "BLOCKED" } else { "DETECTED" }),
            details: AuditDetails::RiskValidation {
                violation_type: violation_type.to_string(),
                limit_type: limit_type.to_string(),
                current_value,
                limit_value,
                strategy,
            },
            success: !blocked,
            error_message: None,
            execution_time_ms: None,
            metadata: HashMap::new(),
        };
        
        self.add_entry(entry).await
    }
    
    pub async fn log_system_event(
        &self,
        component: &str,
        event: &str,
        metrics: HashMap<String, f64>,
        severity: AuditSeverity,
    ) -> Result<()> {
        if !self.config.log_system_events {
            return Ok(());
        }
        
        let entry = AuditEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: AuditEventType::SystemEvent,
            severity,
            user_id: None,
            session_id: None,
            ip_address: None,
            user_agent: None,
            resource: Some(component.to_string()),
            action: event.to_string(),
            details: AuditDetails::SystemEvent {
                component: component.to_string(),
                event: event.to_string(),
                metrics,
            },
            success: true,
            error_message: None,
            execution_time_ms: None,
            metadata: HashMap::new(),
        };
        
        self.add_entry(entry).await
    }
    
    pub async fn log_security_event(
        &self,
        event_type: &str,
        threat_level: &str,
        source_ip: Option<String>,
        blocked: bool,
        details: HashMap<String, String>,
    ) -> Result<()> {
        let entry = AuditEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: AuditEventType::SecurityEvent,
            severity: if blocked { AuditSeverity::Critical } else { AuditSeverity::Warning },
            user_id: None,
            session_id: None,
            ip_address: source_ip.clone(),
            user_agent: None,
            resource: None,
            action: format!("SECURITY_EVENT_{}", event_type),
            details: AuditDetails::SecurityEvent {
                event_type: event_type.to_string(),
                threat_level: threat_level.to_string(),
                source_ip,
                blocked,
            },
            success: blocked,
            error_message: None,
            execution_time_ms: None,
            metadata: details,
        };
        
        self.add_entry(entry).await
    }
    
    pub async fn log_compliance_violation(
        &self,
        regulation: &str,
        violation_type: &str,
        description: &str,
        remediation_required: bool,
        user_id: Option<String>,
    ) -> Result<()> {
        let entry = AuditEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: AuditEventType::ComplianceViolation,
            severity: AuditSeverity::Critical,
            user_id,
            session_id: None,
            ip_address: None,
            user_agent: None,
            resource: Some(regulation.to_string()),
            action: "COMPLIANCE_VIOLATION".to_string(),
            details: AuditDetails::ComplianceViolation {
                regulation: regulation.to_string(),
                violation_type: violation_type.to_string(),
                description: description.to_string(),
                remediation_required,
            },
            success: false,
            error_message: None,
            execution_time_ms: None,
            metadata: HashMap::new(),
        };
        
        self.add_entry(entry).await
    }
    
    pub async fn log_performance_issue(
        &self,
        metric_name: &str,
        threshold: f64,
        actual_value: f64,
        duration_ms: u64,
        component: Option<String>,
    ) -> Result<()> {
        let entry = AuditEntry {
            id: Uuid::new_v4(),
            timestamp: Utc::now(),
            event_type: AuditEventType::PerformanceIssue,
            severity: if actual_value > threshold * 2.0 { AuditSeverity::Critical } else { AuditSeverity::Warning },
            user_id: None,
            session_id: None,
            ip_address: None,
            user_agent: None,
            resource: component,
            action: "PERFORMANCE_ISSUE".to_string(),
            details: AuditDetails::PerformanceIssue {
                metric_name: metric_name.to_string(),
                threshold,
                actual_value,
                duration_ms,
            },
            success: false,
            error_message: None,
            execution_time_ms: Some(duration_ms),
            metadata: HashMap::new(),
        };
        
        self.add_entry(entry).await
    }
    
    async fn add_entry(&self, entry: AuditEntry) -> Result<()> {
        let mut audit_log = self.audit_log.write().await;
        
        // Add entry
        audit_log.push(entry);
        
        // Check retention policy
        if audit_log.len() > self.retention_policy.max_entries {
            self.enforce_retention_policy(&mut audit_log).await?;
        }
        
        // Log to file if configured
        if let Some(ref file_path) = self.config.audit_file_path {
            if let Err(e) = self.write_to_file(&audit_log[audit_log.len() - 1], file_path).await {
                error!("Failed to write audit entry to file: {}", e);
            }
        }
        
        Ok(())
    }
    
    async fn enforce_retention_policy(&self, audit_log: &mut Vec<AuditEntry>) -> Result<()> {
        let cutoff_time = Utc::now() - Duration::days(self.retention_policy.retention_days as i64);
        
        // Remove old entries
        let initial_len = audit_log.len();
        audit_log.retain(|entry| entry.timestamp > cutoff_time);
        
        let removed_count = initial_len - audit_log.len();
        if removed_count > 0 {
            info!("Removed {} old audit entries due to retention policy", removed_count);
        }
        
        // Enforce maximum entries limit
        if audit_log.len() > self.retention_policy.max_entries {
            let excess = audit_log.len() - self.retention_policy.max_entries;
            audit_log.drain(0..excess);
            info!("Removed {} oldest audit entries to enforce size limit", excess);
        }
        
        Ok(())
    }
    
    async fn write_to_file(&self, entry: &AuditEntry, file_path: &str) -> Result<()> {
        use tokio::fs::OpenOptions;
        use tokio::io::AsyncWriteExt;
        
        let json = serde_json::to_string(entry)?;
        let line = format!("{}\n", json);
        
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(file_path)
            .await?;
        
        file.write_all(line.as_bytes()).await?;
        file.flush().await?;
        
        Ok(())
    }
    
    pub async fn query_audit_log(
        &self,
        filters: AuditFilters,
        limit: Option<usize>,
    ) -> Result<Vec<AuditEntry>> {
        let audit_log = self.audit_log.read().await;
        
        let mut filtered_entries: Vec<&AuditEntry> = audit_log.iter().collect();
        
        // Apply filters
        if let Some(event_type) = &filters.event_type {
            filtered_entries.retain(|entry| &entry.event_type == event_type);
        }
        
        if let Some(severity) = &filters.severity {
            filtered_entries.retain(|entry| &entry.severity == severity);
        }
        
        if let Some(user_id) = &filters.user_id {
            filtered_entries.retain(|entry| entry.user_id.as_ref().map_or(false, |uid| uid == user_id));
        }
        
        if let Some(start_time) = filters.start_time {
            filtered_entries.retain(|entry| entry.timestamp >= start_time);
        }
        
        if let Some(end_time) = filters.end_time {
            filtered_entries.retain(|entry| entry.timestamp <= end_time);
        }
        
        if let Some(success) = filters.success {
            filtered_entries.retain(|entry| entry.success == success);
        }
        
        // Sort by timestamp (most recent first)
        filtered_entries.sort_by(|a, b| b.timestamp.cmp(&a.timestamp));
        
        // Apply limit
        let result: Vec<AuditEntry> = if let Some(limit) = limit {
            filtered_entries.into_iter().take(limit).cloned().collect()
        } else {
            filtered_entries.into_iter().cloned().collect()
        };
        
        Ok(result)
    }
    
    pub async fn generate_compliance_report(&self, start_date: DateTime<Utc>, end_date: DateTime<Utc>) -> Result<ComplianceReport> {
        let filters = AuditFilters {
            start_time: Some(start_date),
            end_time: Some(end_date),
            ..Default::default()
        };
        
        let entries = self.query_audit_log(filters, None).await?;
        
        let mut report = ComplianceReport {
            period_start: start_date,
            period_end: end_date,
            total_events: entries.len(),
            authentication_events: 0,
            trade_executions: 0,
            risk_violations: 0,
            security_events: 0,
            compliance_violations: 0,
            failed_events: 0,
            critical_events: 0,
            events_by_type: HashMap::new(),
            events_by_severity: HashMap::new(),
            top_users: HashMap::new(),
            unusual_patterns: Vec::new(),
        };
        
        for entry in &entries {
            // Count by type
            *report.events_by_type.entry(format!("{:?}", entry.event_type)).or_insert(0) += 1;
            
            // Count by severity
            *report.events_by_severity.entry(format!("{:?}", entry.severity)).or_insert(0) += 1;
            
            // Count specific event types
            match entry.event_type {
                AuditEventType::Authentication => report.authentication_events += 1,
                AuditEventType::TradeExecution => report.trade_executions += 1,
                AuditEventType::RiskValidation => report.risk_violations += 1,
                AuditEventType::SecurityEvent => report.security_events += 1,
                AuditEventType::ComplianceViolation => report.compliance_violations += 1,
                _ => {}
            }
            
            // Count failures and critical events
            if !entry.success {
                report.failed_events += 1;
            }
            
            if matches!(entry.severity, AuditSeverity::Critical) {
                report.critical_events += 1;
            }
            
            // Count by user
            if let Some(ref user_id) = entry.user_id {
                *report.top_users.entry(user_id.clone()).or_insert(0) += 1;
            }
        }
        
        // Sort top users
        let mut user_counts: Vec<_> = report.top_users.iter().collect();
        user_counts.sort_by(|a, b| b.1.cmp(a.1));
        report.top_users = user_counts.into_iter().take(10).map(|(k, v)| (k.clone(), *v)).collect();
        
        // Detect unusual patterns
        report.unusual_patterns = self.detect_unusual_patterns(&entries).await?;
        
        Ok(report)
    }
    
    async fn detect_unusual_patterns(&self, entries: &[AuditEntry]) -> Result<Vec<String>> {
        let mut patterns = Vec::new();
        
        // Detect high failure rate
        let failure_rate = entries.iter().filter(|e| !e.success).count() as f64 / entries.len() as f64;
        if failure_rate > 0.1 {
            patterns.push(format!("High failure rate detected: {:.1}%", failure_rate * 100.0));
        }
        
        // Detect multiple failed authentications from same IP
        let mut ip_failures: HashMap<String, u32> = HashMap::new();
        for entry in entries {
            if !entry.success && entry.event_type == AuditEventType::Authentication {
                if let Some(ref ip) = entry.ip_address {
                    *ip_failures.entry(ip.clone()).or_insert(0) += 1;
                }
            }
        }
        
        for (ip, count) in ip_failures {
            if count > 10 {
                patterns.push(format!("Multiple failed authentications from IP {}: {}", ip, count));
            }
        }
        
        // Detect unusual trading patterns
        let mut user_trades: HashMap<String, u32> = HashMap::new();
        for entry in entries {
            if entry.event_type == AuditEventType::TradeExecution {
                if let Some(ref user_id) = entry.user_id {
                    *user_trades.entry(user_id.clone()).or_insert(0) += 1;
                }
            }
        }
        
        for (user, count) in user_trades {
            if count > 1000 {
                patterns.push(format!("High trading volume from user {}: {} trades", user, count));
            }
        }
        
        Ok(patterns)
    }
    
    pub async fn get_audit_metrics(&self) -> AuditMetrics {
        let audit_log = self.audit_log.read().await;
        
        let mut events_by_type = HashMap::new();
        let mut events_by_severity = HashMap::new();
        let mut recent_entries = 0;
        let now = Utc::now();
        
        for entry in audit_log.iter() {
            *events_by_type.entry(format!("{:?}", entry.event_type)).or_insert(0) += 1;
            *events_by_severity.entry(format!("{:?}", entry.severity)).or_insert(0) += 1;
            
            if now - entry.timestamp < Duration::hours(24) {
                recent_entries += 1;
            }
        }
        
        AuditMetrics {
            total_entries: audit_log.len(),
            recent_entries_24h: recent_entries,
            events_by_type,
            events_by_severity,
            oldest_entry: audit_log.first().map(|e| e.timestamp),
            newest_entry: audit_log.last().map(|e| e.timestamp),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct AuditFilters {
    pub event_type: Option<AuditEventType>,
    pub severity: Option<AuditSeverity>,
    pub user_id: Option<String>,
    pub start_time: Option<DateTime<Utc>>,
    pub end_time: Option<DateTime<Utc>>,
    pub success: Option<bool>,
    pub resource: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplianceReport {
    pub period_start: DateTime<Utc>,
    pub period_end: DateTime<Utc>,
    pub total_events: usize,
    pub authentication_events: usize,
    pub trade_executions: usize,
    pub risk_violations: usize,
    pub security_events: usize,
    pub compliance_violations: usize,
    pub failed_events: usize,
    pub critical_events: usize,
    pub events_by_type: HashMap<String, usize>,
    pub events_by_severity: HashMap<String, usize>,
    pub top_users: HashMap<String, u32>,
    pub unusual_patterns: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditMetrics {
    pub total_entries: usize,
    pub recent_entries_24h: usize,
    pub events_by_type: HashMap<String, usize>,
    pub events_by_severity: HashMap<String, usize>,
    pub oldest_entry: Option<DateTime<Utc>>,
    pub newest_entry: Option<DateTime<Utc>>,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            log_all_requests: false,
            log_sensitive_operations: true,
            log_failed_authentications: true,
            log_trades: true,
            log_risk_violations: true,
            log_system_events: true,
            enable_compliance_mode: true,
            audit_file_path: Some("audit.log".to_string()),
        }
    }
}

impl Default for RetentionPolicy {
    fn default() -> Self {
        Self {
            retention_days: 90,
            max_entries: 100000,
            archive_old_entries: true,
            compression_enabled: true,
        }
    }
}

impl Default for AuditFilters {
    fn default() -> Self {
        Self {
            event_type: None,
            severity: None,
            user_id: None,
            start_time: None,
            end_time: None,
            success: None,
            resource: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_audit_logging() {
        let config = AuditConfig::default();
        let retention_policy = RetentionPolicy::default();
        let audit_service = AuditService::new(config, retention_policy);
        
        // Log authentication event
        audit_service.log_authentication(
            "user123",
            "session456",
            "127.0.0.1",
            "Mozilla/5.0",
            "api_key",
            Some("key_789".to_string()),
            vec!["read_markets".to_string()],
            true,
            None,
        ).await.unwrap();
        
        // Query audit log
        let filters = AuditFilters {
            event_type: Some(AuditEventType::Authentication),
            ..Default::default()
        };
        
        let entries = audit_service.query_audit_log(filters, Some(10)).await.unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].success);
    }
    
    #[tokio::test]
    async fn test_trade_execution_audit() {
        let config = AuditConfig::default();
        let retention_policy = RetentionPolicy::default();
        let audit_service = AuditService::new(config, retention_policy);
        
        audit_service.log_trade_execution(
            "user123",
            "session456",
            StrategyType::SingleMarketArbitrage,
            "market_789",
            2.5,
            1000.0,
            45,
            Some(150000),
            Some("0x123...".to_string()),
            true,
            None,
        ).await.unwrap();
        
        let filters = AuditFilters {
            event_type: Some(AuditEventType::TradeExecution),
            ..Default::default()
        };
        
        let entries = audit_service.query_audit_log(filters, None).await.unwrap();
        assert_eq!(entries.len(), 1);
        
        if let AuditDetails::TradeExecution { strategy, .. } = &entries[0].details {
            assert_eq!(*strategy, StrategyType::SingleMarketArbitrage);
        }
    }
    
    #[tokio::test]
    async fn test_compliance_report() {
        let config = AuditConfig::default();
        let retention_policy = RetentionPolicy::default();
        let audit_service = AuditService::new(config, retention_policy);
        
        // Add some test entries
        audit_service.log_authentication(
            "user1", "session1", "127.0.0.1", "test", "api_key", None, vec![], true, None
        ).await.unwrap();
        
        audit_service.log_trade_execution(
            "user1", "session1", StrategyType::NegRiskConvert, "market1", 3.0, 2000.0, 50, None, None, true, None
        ).await.unwrap();
        
        let report = audit_service.generate_compliance_report(
            Utc::now() - Duration::hours(1),
            Utc::now(),
        ).await.unwrap();
        
        assert_eq!(report.total_events, 2);
        assert_eq!(report.authentication_events, 1);
        assert_eq!(report.trade_executions, 1);
    }
}
