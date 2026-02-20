use crate::types::{ArbOpportunity, ExecutionRecord, EngineStats, StrategyType, Market};
use crate::risk::RiskEngine;
use crate::executor::Executor;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use std::collections::HashMap;
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{info, warn, error, debug};
use anyhow::Result;
use serde::{Serialize, Deserialize};
use uuid::Uuid;

pub struct MonitoringSystem {
    pub metrics: Arc<RwLock<EngineMetrics>>,
    pub alerts: Arc<RwLock<Vec<Alert>>>,
    pub performance_tracker: Arc<RwLock<PerformanceTracker>>,
    pub health_checker: HealthChecker,
    pub alert_thresholds: AlertThresholds,
    pub notification_channels: Vec<NotificationChannel>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineMetrics {
    // Core performance metrics
    pub total_opportunities: u64,
    pub executed_trades: u64,
    pub successful_trades: u64,
    pub failed_trades: u64,
    pub total_profit: Decimal,
    pub total_volume: Decimal,
    pub average_profit_per_trade: Decimal,
    
    // Strategy-specific metrics
    pub strategy_metrics: HashMap<StrategyType, StrategyMetrics>,
    
    // Timing metrics
    pub average_detection_latency: f64,
    pub average_execution_latency: f64,
    pub p95_execution_latency: f64,
    pub p99_execution_latency: f64,
    
    // Risk metrics
    pub current_drawdown: Decimal,
    pub max_drawdown: Decimal,
    pub daily_pnl: Decimal,
    pub var_95: Decimal, // Value at Risk (95% confidence)
    
    // Market metrics
    pub active_markets: usize,
    pub monitored_markets: usize,
    pub market_coverage: f64,
    
    // System metrics
    pub uptime_seconds: u64,
    pub memory_usage_mb: f64,
    pub cpu_usage_percent: f64,
    pub error_rate: f64,
    
    // Time-based metrics
    pub hourly_pnl: HashMap<String, Decimal>,
    pub daily_stats: HashMap<String, DailyStats>,
    
    pub last_updated: chrono::DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyMetrics {
    pub strategy: StrategyType,
    pub opportunities_detected: u64,
    pub trades_executed: u64,
    pub success_rate: f64,
    pub average_profit: Decimal,
    pub total_profit: Decimal,
    pub average_latency: f64,
    pub sharpe_ratio: f64,
    pub max_consecutive_losses: u32,
    pub current_streak: u32,
    pub last_execution: Option<chrono::DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyStats {
    pub date: String,
    pub pnl: Decimal,
    pub trades: u64,
    pub success_rate: f64,
    pub volume: Decimal,
    pub best_trade: Option<TradeSummary>,
    pub worst_trade: Option<TradeSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeSummary {
    pub strategy: StrategyType,
    pub profit: Decimal,
    pub latency_ms: u64,
    pub market: String,
}

#[derive(Debug, Clone)]
pub struct Alert {
    pub id: Uuid,
    pub level: AlertLevel,
    pub category: AlertCategory,
    pub message: String,
    pub details: Option<String>,
    pub timestamp: chrono::DateTime<Utc>,
    pub resolved: bool,
    pub resolved_at: Option<chrono::DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertLevel {
    Info,
    Warning,
    Error,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertCategory {
    Performance,
    Risk,
    System,
    Market,
    Execution,
}

#[derive(Debug, Clone)]
pub struct AlertThresholds {
    pub max_drawdown_percent: f64,
    pub min_success_rate: f64,
    pub max_latency_ms: f64,
    pub min_profit_threshold: Decimal,
    pub max_error_rate: f64,
    pub max_memory_usage_mb: f64,
    pub max_cpu_usage_percent: f64,
}

#[derive(Debug, Clone)]
pub enum NotificationChannel {
    Email(String),
    Slack(String),
    Discord(String),
    Webhook(String),
}

#[derive(Debug, Clone)]
pub struct PerformanceTracker {
    pub latency_samples: Vec<LatencySample>,
    pub profit_samples: Vec<ProfitSample>,
    pub error_samples: Vec<ErrorSample>,
    pub max_samples: usize,
}

#[derive(Debug, Clone)]
pub struct LatencySample {
    pub timestamp: chrono::DateTime<Utc>,
    pub strategy: StrategyType,
    pub latency_ms: u64,
    pub success: bool,
}

#[derive(Debug, Clone)]
pub struct ProfitSample {
    pub timestamp: chrono::DateTime<Utc>,
    pub strategy: StrategyType,
    pub profit: Decimal,
    pub cost: Decimal,
}

#[derive(Debug, Clone)]
pub struct ErrorSample {
    pub timestamp: chrono::DateTime<Utc>,
    pub error_type: String,
    pub context: String,
    pub severity: AlertLevel,
}

pub struct HealthChecker {
    pub last_health_check: chrono::DateTime<Utc>,
    pub health_status: HealthStatus,
    pub checks: Vec<HealthCheck>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
    Critical,
}

#[derive(Debug, Clone)]
pub struct HealthCheck {
    pub name: String,
    pub status: HealthStatus,
    pub message: String,
    pub last_check: chrono::DateTime<Utc>,
}

impl MonitoringSystem {
    pub fn new() -> Self {
        Self {
            metrics: Arc::new(RwLock::new(EngineMetrics::new())),
            alerts: Arc::new(RwLock::new(Vec::new())),
            performance_tracker: Arc::new(RwLock::new(PerformanceTracker::new())),
            health_checker: HealthChecker::new(),
            alert_thresholds: AlertThresholds::default(),
            notification_channels: vec![],
        }
    }
    
    pub async fn initialize(&mut self) -> Result<()> {
        info!("Initializing monitoring system");
        
        // Start monitoring tasks
        self.start_metrics_collection().await?;
        self.start_health_checks().await?;
        self.start_alert_processing().await?;
        self.start_performance_analysis().await?;
        
        Ok(())
    }
    
    pub async fn record_opportunity(&self, opportunity: &ArbOpportunity) {
        let mut metrics = self.metrics.write().await;
        metrics.total_opportunities += 1;
        
        // Update strategy metrics
        let strategy_metrics = metrics.strategy_metrics
            .entry(opportunity.strategy.clone())
            .or_insert_with(|| StrategyMetrics::new(opportunity.strategy.clone()));
        
        strategy_metrics.opportunities_detected += 1;
        
        metrics.last_updated = Utc::now();
    }
    
    pub async fn record_execution(&self, record: &ExecutionRecord, opportunity: &ArbOpportunity) {
        let mut metrics = self.metrics.write().await;
        let mut tracker = self.performance_tracker.write().await;
        
        // Update core metrics
        metrics.executed_trades += 1;
        metrics.total_volume += opportunity.cost;
        
        match record.status {
            crate::types::ExecutionStatus::Filled => {
                metrics.successful_trades += 1;
                metrics.total_profit += opportunity.profit_pct * opportunity.cost / dec!(100);
                metrics.daily_pnl += opportunity.profit_pct * opportunity.cost / dec!(100);
            }
            _ => {
                metrics.failed_trades += 1;
                metrics.daily_pnl -= opportunity.cost * dec!(0.001); // Small loss for failed execution
            }
        }
        
        // Update strategy metrics
        if let Some(strategy_metrics) = metrics.strategy_metrics.get_mut(&opportunity.strategy) {
            strategy_metrics.trades_executed += 1;
            strategy_metrics.total_profit += opportunity.profit_pct * opportunity.cost / dec!(100);
            strategy_metrics.last_execution = Some(Utc::now());
            
            if record.status == crate::types::ExecutionStatus::Filled {
                strategy_metrics.current_streak += 1;
            } else {
                strategy_metrics.current_streak = 0;
            }
        }
        
        // Record latency sample
        tracker.latency_samples.push(LatencySample {
            timestamp: Utc::now(),
            strategy: opportunity.strategy.clone(),
            latency_ms: record.latency_ms,
            success: record.status == crate::types::ExecutionStatus::Filled,
        });
        
        // Record profit sample
        tracker.profit_samples.push(ProfitSample {
            timestamp: Utc::now(),
            strategy: opportunity.strategy.clone(),
            profit: opportunity.profit_pct * opportunity.cost / dec!(100),
            cost: opportunity.cost,
        });
        
        // Trim samples if needed
        if tracker.latency_samples.len() > tracker.max_samples {
            tracker.latency_samples.remove(0);
        }
        if tracker.profit_samples.len() > tracker.max_samples {
            tracker.profit_samples.remove(0);
        }
        
        // Update calculated metrics
        self.update_calculated_metrics(&mut metrics).await;
        
        // Check for alerts
        self.check_alert_conditions(record, opportunity).await;
        
        metrics.last_updated = Utc::now();
    }
    
    async fn update_calculated_metrics(&self, metrics: &mut EngineMetrics) {
        // Calculate average profit per trade
        if metrics.executed_trades > 0 {
            metrics.average_profit_per_trade = metrics.total_profit / Decimal::from(metrics.executed_trades);
        }
        
        // Calculate success rate
        if metrics.executed_trades > 0 {
            let success_rate = metrics.successful_trades as f64 / metrics.executed_trades as f64;
            
            // Update strategy success rates
            for strategy_metrics in metrics.strategy_metrics.values_mut() {
                if strategy_metrics.trades_executed > 0 {
                    strategy_metrics.success_rate = strategy_metrics.trades_executed as f64 / metrics.executed_trades as f64;
                }
            }
        }
        
        // Update latency metrics
        self.update_latency_metrics(metrics).await;
        
        // Update risk metrics
        self.update_risk_metrics(metrics).await;
    }
    
    async fn update_latency_metrics(&self, metrics: &mut EngineMetrics) {
        let tracker = self.performance_tracker.read().await;
        
        if tracker.latency_samples.is_empty() {
            return;
        }
        
        let latencies: Vec<u64> = tracker.latency_samples
            .iter()
            .map(|s| s.latency_ms)
            .collect();
        
        let sum: u64 = latencies.iter().sum();
        metrics.average_execution_latency = sum as f64 / latencies.len() as f64;
        
        // Calculate percentiles
        let mut sorted_latencies = latencies;
        sorted_latencies.sort_unstable();
        
        let p95_index = (sorted_latencies.len() as f64 * 0.95) as usize;
        let p99_index = (sorted_latencies.len() as f64 * 0.99) as usize;
        
        if p95_index < sorted_latencies.len() {
            metrics.p95_execution_latency = sorted_latencies[p95_index] as f64;
        }
        if p99_index < sorted_latencies.len() {
            metrics.p99_execution_latency = sorted_latencies[p99_index] as f64;
        }
    }
    
    async fn update_risk_metrics(&self, metrics: &mut EngineMetrics) {
        // Calculate current drawdown
        let peak_profit = metrics.total_profit;
        let current_profit = metrics.daily_pnl;
        
        if peak_profit > Decimal::ZERO {
            metrics.current_drawdown = (peak_profit - current_profit) / peak_profit * dec!(100);
            metrics.max_drawdown = metrics.max_drawdown.max(metrics.current_drawdown);
        }
        
        // Calculate VaR (simplified)
        let tracker = self.performance_tracker.read().await;
        if tracker.profit_samples.len() > 30 {
            let profits: Vec<Decimal> = tracker.profit_samples
                .iter()
                .map(|s| s.profit)
                .collect();
            
            let mut sorted_profits = profits;
            sorted_profits.sort_unstable();
            
            let var_5_index = (sorted_profits.len() as f64 * 0.05) as usize;
            if var_5_index < sorted_profits.len() {
                metrics.var_95 = sorted_profits[var_5_index].abs();
            }
        }
    }
    
    async fn check_alert_conditions(&self, record: &ExecutionRecord, opportunity: &ArbOpportunity) {
        let mut alerts = self.alerts.write().await;
        
        // Check for high latency
        if record.latency_ms > self.alert_thresholds.max_latency_ms as u64 {
            alerts.push(Alert {
                id: Uuid::new_v4(),
                level: AlertLevel::Warning,
                category: AlertCategory::Performance,
                message: format!("High execution latency: {}ms for {}", record.latency_ms, opportunity.strategy),
                details: Some(format!("Market: {}, Expected: {}ms", opportunity.market_title, 50)),
                timestamp: Utc::now(),
                resolved: false,
                resolved_at: None,
            });
        }
        
        // Check for execution failure
        if record.status != crate::types::ExecutionStatus::Filled {
            alerts.push(Alert {
                id: Uuid::new_v4(),
                level: AlertLevel::Error,
                category: AlertCategory::Execution,
                message: format!("Execution failed: {} for {}", record.status, opportunity.strategy),
                details: Some(format!("Market: {}, Cost: ${}", opportunity.market_title, opportunity.cost)),
                timestamp: Utc::now(),
                resolved: false,
                resolved_at: None,
            });
        }
        
        // Check drawdown
        let metrics = self.metrics.read().await;
        if metrics.current_drawdown > self.alert_thresholds.max_drawdown_percent {
            alerts.push(Alert {
                id: Uuid::new_v4(),
                level: AlertLevel::Critical,
                category: AlertCategory::Risk,
                message: format!("Maximum drawdown exceeded: {}%", metrics.current_drawdown),
                details: Some(format!("Current PnL: ${}, Threshold: {}%", metrics.daily_pnl, self.alert_thresholds.max_drawdown_percent)),
                timestamp: Utc::now(),
                resolved: false,
                resolved_at: None,
            });
        }
        
        // Keep only recent alerts
        alerts.retain(|alert| (Utc::now() - alert.timestamp).num_hours() < 24);
    }
    
    async fn start_metrics_collection(&self) -> Result<()> {
        let metrics = self.metrics.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(60));
            
            loop {
                interval.tick().await;
                
                // Update system metrics
                let mut metrics = metrics.write().await;
                metrics.uptime_seconds = (Utc::now() - chrono::DateTime::from_timestamp(0, 0).unwrap()).num_seconds() as u64;
                
                // Simulate system metrics (in production, would use actual system monitoring)
                metrics.memory_usage_mb = 100.0 + (rand::random::<f64>() * 200.0);
                metrics.cpu_usage_percent = 10.0 + (rand::random::<f64>() * 30.0);
                
                metrics.last_updated = Utc::now();
                
                debug!("System metrics updated");
            }
        });
        
        Ok(())
    }
    
    async fn start_health_checks(&self) -> Result<()> {
        let health_checker = self.health_checker.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(30));
            
            loop {
                interval.tick().await;
                
                health_checker.perform_health_checks().await;
            }
        });
        
        Ok(())
    }
    
    async fn start_alert_processing(&self) -> Result<()> {
        let alerts = self.alerts.clone();
        let notification_channels = self.notification_channels.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(10));
            
            loop {
                interval.tick().await;
                
                let mut alerts = alerts.write().await;
                
                // Process unresolved alerts
                for alert in alerts.iter_mut() {
                    if !alert.resolved && alert.level == AlertLevel::Critical {
                        // Send notifications for critical alerts
                        for channel in &notification_channels {
                            if let Err(e) = Self::send_notification(channel, alert).await {
                                error!("Failed to send alert notification: {}", e);
                            }
                        }
                        
                        // Auto-resolve info alerts after 5 minutes
                        if alert.level == AlertLevel::Info && (Utc::now() - alert.timestamp).num_minutes() > 5 {
                            alert.resolved = true;
                            alert.resolved_at = Some(Utc::now());
                        }
                    }
                }
            }
        });
        
        Ok(())
    }
    
    async fn start_performance_analysis(&self) -> Result<()> {
        let metrics = self.metrics.clone();
        let tracker = self.performance_tracker.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(300)); // Every 5 minutes
            
            loop {
                interval.tick().await;
                
                // Analyze performance trends
                Self::analyze_performance_trends(&metrics, &tracker).await;
            }
        });
        
        Ok(())
    }
    
    async fn analyze_performance_trends(
        metrics: &Arc<RwLock<EngineMetrics>>,
        tracker: &Arc<RwLock<PerformanceTracker>>,
    ) {
        let metrics_read = metrics.read().await;
        let tracker_read = tracker.read().await;
        
        // Analyze strategy performance
        for (strategy, strategy_metrics) in &metrics_read.strategy_metrics {
            if strategy_metrics.trades_executed > 10 {
                let sharpe_ratio = Self::calculate_sharpe_ratio(&tracker_read, strategy);
                
                if sharpe_ratio < 1.0 {
                    warn!("Strategy {} has low Sharpe ratio: {:.2}", strategy, sharpe_ratio);
                }
                
                if strategy_metrics.success_rate < 0.8 {
                    warn!("Strategy {} has low success rate: {:.1}%", strategy, strategy_metrics.success_rate * 100.0);
                }
            }
        }
    }
    
    fn calculate_sharpe_ratio(tracker: &PerformanceTracker, strategy: &StrategyType) -> f64 {
        let profits: Vec<f64> = tracker.profit_samples
            .iter()
            .filter(|s| &s.strategy == strategy)
            .map(|s| s.profit.to_string().parse::<f64>().unwrap_or(0.0))
            .collect();
        
        if profits.len() < 2 {
            return 0.0;
        }
        
        let mean = profits.iter().sum::<f64>() / profits.len() as f64;
        let variance = profits.iter()
            .map(|p| (p - mean).powi(2))
            .sum::<f64>() / (profits.len() - 1) as f64;
        let std_dev = variance.sqrt();
        
        if std_dev == 0.0 {
            return 0.0;
        }
        
        // Assuming risk-free rate of 2% annually
        let risk_free_rate = 0.02;
        (mean - risk_free_rate) / std_dev
    }
    
    async fn send_notification(channel: &NotificationChannel, alert: &Alert) -> Result<()> {
        match channel {
            NotificationChannel::Email(_) => {
                // Implement email notification
                info!("Sending email alert: {}", alert.message);
            }
            NotificationChannel::Slack(_) => {
                // Implement Slack notification
                info!("Sending Slack alert: {}", alert.message);
            }
            NotificationChannel::Discord(_) => {
                // Implement Discord notification
                info!("Sending Discord alert: {}", alert.message);
            }
            NotificationChannel::Webhook(_) => {
                // Implement webhook notification
                info!("Sending webhook alert: {}", alert.message);
            }
        }
        
        Ok(())
    }
    
    pub async fn get_metrics_summary(&self) -> EngineMetrics {
        self.metrics.read().await.clone()
    }
    
    pub async fn get_recent_alerts(&self, limit: usize) -> Vec<Alert> {
        let alerts = self.alerts.read().await;
        alerts.iter()
            .take(limit)
            .cloned()
            .collect()
    }
    
    pub async fn get_health_status(&self) -> HealthStatus {
        self.health_checker.health_status.clone()
    }
}

impl Default for AlertThresholds {
    fn default() -> Self {
        Self {
            max_drawdown_percent: 10.0,
            min_success_rate: 0.8,
            max_latency_ms: 200.0,
            min_profit_threshold: dec!(0.01),
            max_error_rate: 0.05,
            max_memory_usage_mb: 1000.0,
            max_cpu_usage_percent: 80.0,
        }
    }
}

impl EngineMetrics {
    pub fn new() -> Self {
        Self {
            total_opportunities: 0,
            executed_trades: 0,
            successful_trades: 0,
            failed_trades: 0,
            total_profit: Decimal::ZERO,
            total_volume: Decimal::ZERO,
            average_profit_per_trade: Decimal::ZERO,
            strategy_metrics: HashMap::new(),
            average_detection_latency: 0.0,
            average_execution_latency: 0.0,
            p95_execution_latency: 0.0,
            p99_execution_latency: 0.0,
            current_drawdown: Decimal::ZERO,
            max_drawdown: Decimal::ZERO,
            daily_pnl: Decimal::ZERO,
            var_95: Decimal::ZERO,
            active_markets: 0,
            monitored_markets: 0,
            market_coverage: 0.0,
            uptime_seconds: 0,
            memory_usage_mb: 0.0,
            cpu_usage_percent: 0.0,
            error_rate: 0.0,
            hourly_pnl: HashMap::new(),
            daily_stats: HashMap::new(),
            last_updated: Utc::now(),
        }
    }
}

impl StrategyMetrics {
    pub fn new(strategy: StrategyType) -> Self {
        Self {
            strategy,
            opportunities_detected: 0,
            trades_executed: 0,
            success_rate: 0.0,
            average_profit: Decimal::ZERO,
            total_profit: Decimal::ZERO,
            average_latency: 0.0,
            sharpe_ratio: 0.0,
            max_consecutive_losses: 0,
            current_streak: 0,
            last_execution: None,
        }
    }
}

impl PerformanceTracker {
    pub fn new() -> Self {
        Self {
            latency_samples: Vec::new(),
            profit_samples: Vec::new(),
            error_samples: Vec::new(),
            max_samples: 10000,
        }
    }
}

impl HealthChecker {
    pub fn new() -> Self {
        Self {
            last_health_check: Utc::now(),
            health_status: HealthStatus::Healthy,
            checks: vec![
                HealthCheck {
                    name: "Memory Usage".to_string(),
                    status: HealthStatus::Healthy,
                    message: "Normal".to_string(),
                    last_check: Utc::now(),
                },
                HealthCheck {
                    name: "CPU Usage".to_string(),
                    status: HealthStatus::Healthy,
                    message: "Normal".to_string(),
                    last_check: Utc::now(),
                },
                HealthCheck {
                    name: "Network Connectivity".to_string(),
                    status: HealthStatus::Healthy,
                    message: "Connected".to_string(),
                    last_check: Utc::now(),
                },
            ],
        }
    }
    
    pub async fn perform_health_checks(&mut self) {
        // Simulate health checks
        for check in &mut self.checks {
            check.last_check = Utc::now();
            
            // Randomly simulate health issues for demonstration
            let health_score = rand::random::<f64>();
            
            match check.name.as_str() {
                "Memory Usage" => {
                    if health_score < 0.1 {
                        check.status = HealthStatus::Critical;
                        check.message = "Memory usage > 90%".to_string();
                    } else if health_score < 0.3 {
                        check.status = HealthStatus::Degraded;
                        check.message = "Memory usage > 70%".to_string();
                    } else {
                        check.status = HealthStatus::Healthy;
                        check.message = "Normal".to_string();
                    }
                }
                "CPU Usage" => {
                    if health_score < 0.1 {
                        check.status = HealthStatus::Critical;
                        check.message = "CPU usage > 95%".to_string();
                    } else if health_score < 0.2 {
                        check.status = HealthStatus::Degraded;
                        check.message = "CPU usage > 80%".to_string();
                    } else {
                        check.status = HealthStatus::Healthy;
                        check.message = "Normal".to_string();
                    }
                }
                "Network Connectivity" => {
                    if health_score < 0.05 {
                        check.status = HealthStatus::Critical;
                        check.message = "Network disconnected".to_string();
                    } else if health_score < 0.15 {
                        check.status = HealthStatus::Degraded;
                        check.message = "High latency".to_string();
                    } else {
                        check.status = HealthStatus::Healthy;
                        check.message = "Connected".to_string();
                    }
                }
                _ => {
                    check.status = HealthStatus::Healthy;
                    check.message = "OK".to_string();
                }
            }
        }
        
        // Update overall health status
        let critical_count = self.checks.iter().filter(|c| c.status == HealthStatus::Critical).count();
        let degraded_count = self.checks.iter().filter(|c| c.status == HealthStatus::Degraded).count();
        
        self.health_status = if critical_count > 0 {
            HealthStatus::Critical
        } else if degraded_count > 0 {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        };
        
        self.last_health_check = Utc::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_monitoring_system_creation() {
        let monitoring = MonitoringSystem::new();
        
        let thresholds = &monitoring.alert_thresholds;
        assert_eq!(thresholds.max_drawdown_percent, 10.0);
        assert_eq!(thresholds.min_success_rate, 0.8);
        assert_eq!(thresholds.max_latency_ms, 200.0);
    }
    
    #[test]
    fn test_health_checker() {
        let mut health_checker = HealthChecker::new();
        
        assert_eq!(health_checker.health_status, HealthStatus::Healthy);
        assert_eq!(health_checker.checks.len(), 3);
    }
    
    #[test]
    fn test_strategy_metrics() {
        let strategy = StrategyType::SingleMarketArbitrage;
        let metrics = StrategyMetrics::new(strategy.clone());
        
        assert_eq!(metrics.strategy, strategy);
        assert_eq!(metrics.opportunities_detected, 0);
        assert_eq!(metrics.trades_executed, 0);
    }
}
