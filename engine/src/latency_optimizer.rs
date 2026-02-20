use crate::types::{Market, ArbOpportunity, StrategyType};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use std::collections::HashMap;
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{info, warn, debug, error};
use anyhow::Result;
use std::time::{Duration, Instant};

pub struct LatencyOptimizer {
    pub execution_latencies: Arc<RwLock<HashMap<StrategyType, LatencyMetrics>>>,
    pub network_latencies: Arc<RwLock<Vec<NetworkMeasurement>>>,
    pub optimization_settings: OptimizationSettings,
    pub fast_path_enabled: bool,
    pub adaptive_routing: bool,
}

#[derive(Debug, Clone)]
pub struct OptimizationSettings {
    pub max_acceptable_latency: u64, // milliseconds
    pub fast_path_threshold: u64,   // below this, use fast path
    pub bundle_timeout: u64,        // max wait time for bundles
    pub retry_attempts: usize,
    pub circuit_breaker_threshold: f64, // failure rate to trigger circuit breaker
    pub adaptive_gas_pricing: bool,
    pub prefer_private_mempool: bool,
}

#[derive(Debug, Clone)]
pub struct LatencyMetrics {
    pub strategy: StrategyType,
    pub avg_latency: f64,
    pub p95_latency: f64,
    pub p99_latency: f64,
    pub min_latency: u64,
    pub max_latency: u64,
    pub sample_count: u64,
    pub success_rate: f64,
    pub last_updated: chrono::DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct NetworkMeasurement {
    pub timestamp: chrono::DateTime<Utc>,
    pub latency_ms: u64,
    pub endpoint: String,
    pub success: bool,
}

#[derive(Debug, Clone)]
pub struct ExecutionPlan {
    pub strategy: ExecutionStrategy,
    pub estimated_latency: u64,
    pub confidence: f64,
    pub fallback_plans: Vec<ExecutionStrategy>,
}

#[derive(Debug, Clone)]
pub enum ExecutionStrategy {
    Direct { priority: u64 },
    Bundle { relay: String, tip: u64 },
    FastPath { endpoint: String },
    Adaptive { routes: Vec<String> },
}

impl LatencyOptimizer {
    pub fn new() -> Self {
        Self {
            execution_latencies: Arc::new(RwLock::new(HashMap::new())),
            network_latencies: Arc::new(RwLock::new(Vec::new())),
            optimization_settings: OptimizationSettings {
                max_acceptable_latency: 100, // 100ms max
                fast_path_threshold: 30,     // Below 30ms use fast path
                bundle_timeout: 3000,        // 3 second bundle timeout
                retry_attempts: 3,
                circuit_breaker_threshold: 0.7, // 70% failure rate
                adaptive_gas_pricing: true,
                prefer_private_mempool: true,
            },
            fast_path_enabled: true,
            adaptive_routing: true,
        }
    }
    
    pub async fn initialize(&mut self) -> Result<()> {
        info!("Initializing latency optimizer");
        
        // Initialize baseline metrics for all strategies
        let mut latencies = self.execution_latencies.write().await;
        
        let strategies = vec![
            StrategyType::SingleMarketArbitrage,
            StrategyType::CrossConditionalArbitrage,
            StrategyType::MultiOutcomeArbitrage,
            StrategyType::NegRiskConvert,
            StrategyType::HighProbabilityBond,
            StrategyType::LatencySniping,
            StrategyType::IntraMarketMispricing,
            StrategyType::EndStageResolutionTiming,
            StrategyType::BundleAtomic,
        ];
        
        for strategy in strategies {
            let baseline_metrics = LatencyMetrics {
                strategy: strategy.clone(),
                avg_latency: self.get_baseline_latency(&strategy),
                p95_latency: self.get_baseline_latency(&strategy) * 1.5,
                p99_latency: self.get_baseline_latency(&strategy) * 2.0,
                min_latency: self.get_baseline_latency(&strategy) / 2,
                max_latency: self.get_baseline_latency(&strategy) * 3,
                sample_count: 0,
                success_rate: 0.95,
                last_updated: Utc::now(),
            };
            
            latencies.insert(strategy, baseline_metrics);
        }
        
        // Start network monitoring
        self.start_network_monitoring().await;
        
        // Start optimization loop
        self.start_optimization_loop().await;
        
        Ok(())
    }
    
    fn get_baseline_latency(&self, strategy: &StrategyType) -> f64 {
        match strategy {
            StrategyType::LatencySniping => 15.0,      // Fastest
            StrategyType::SingleMarketArbitrage => 25.0,
            StrategyType::HighProbabilityBond => 30.0,
            StrategyType::EndStageResolutionTiming => 35.0,
            StrategyType::IntraMarketMispricing => 40.0,
            StrategyType::MultiOutcomeArbitrage => 45.0,
            StrategyType::BundleAtomic => 50.0,
            StrategyType::NegRiskConvert => 55.0,      // Slower due to CONVERT
            StrategyType::CrossConditionalArbitrage => 60.0, // Slowest
        }
    }
    
    pub async fn create_execution_plan(&self, opp: &ArbOpportunity) -> Result<ExecutionPlan> {
        let strategy_metrics = self.execution_latencies.read().await;
        
        if let Some(metrics) = strategy_metrics.get(&opp.strategy) {
            let estimated_latency = self.estimate_execution_latency(opp, metrics).await?;
            let confidence = self.calculate_execution_confidence(opp, metrics).await?;
            
            let primary_strategy = self.select_optimal_strategy(opp, estimated_latency).await?;
            let fallback_plans = self.generate_fallback_plans(opp, &primary_strategy).await?;
            
            Ok(ExecutionPlan {
                strategy: primary_strategy,
                estimated_latency,
                confidence,
                fallback_plans,
            })
        } else {
            // Fallback to default strategy
            Ok(ExecutionPlan {
                strategy: ExecutionStrategy::Direct { priority: 1 },
                estimated_latency: 50,
                confidence: 0.8,
                fallback_plans: vec![],
            })
        }
    }
    
    async fn estimate_execution_latency(&self, opp: &ArbOpportunity, metrics: &LatencyMetrics) -> Result<u64> {
        let base_latency = metrics.avg_latency;
        
        // Adjust based on market conditions
        let market_factor = self.calculate_market_latency_factor(opp).await?;
        let network_factor = self.calculate_network_latency_factor().await?;
        let congestion_factor = self.calculate_congestion_factor().await?;
        
        let adjusted_latency = base_latency * market_factor * network_factor * congestion_factor;
        
        Ok(adjusted_latency as u64)
    }
    
    async fn calculate_market_latency_factor(&self, opp: &ArbOpportunity) -> Result<f64> {
        // Different markets have different latency characteristics
        let market_factor = match opp.strategy {
            StrategyType::LatencySniping => {
                // Latency sniping is highly sensitive to market conditions
                if opp.liquidity_depth > dec!(100000) {
                    0.8 // High liquidity = lower latency
                } else {
                    1.3 // Low liquidity = higher latency
                }
            }
            StrategyType::NegRiskConvert => {
                // CONVERT operations are more predictable
                1.0
            }
            _ => {
                // Standard market conditions
                1.0 + (rand::random::<f64>() * 0.2 - 0.1) // ±10% variance
            }
        };
        
        Ok(market_factor)
    }
    
    async fn calculate_network_latency_factor(&self) -> Result<f64> {
        let network_measurements = self.network_latencies.read().await;
        
        if network_measurements.is_empty() {
            return Ok(1.0);
        }
        
        let recent_measurements: Vec<_> = network_measurements
            .iter()
            .filter(|m| (Utc::now() - m.timestamp).num_seconds() < 300) // Last 5 minutes
            .collect();
        
        if recent_measurements.is_empty() {
            return Ok(1.0);
        }
        
        let avg_latency = recent_measurements.iter()
            .map(|m| m.latency_ms as f64)
            .sum::<f64>() / recent_measurements.len() as f64;
        
        // Baseline expected network latency is 20ms
        let baseline = 20.0;
        Ok(avg_latency / baseline)
    }
    
    async fn calculate_congestion_factor(&self) -> Result<f64> {
        // Simulate network congestion detection
        // In production, this would analyze actual mempool conditions
        
        let congestion_level = rand::random::<f64>(); // 0.0 to 1.0
        
        if congestion_level < 0.3 {
            Ok(1.0) // Low congestion
        } else if congestion_level < 0.7 {
            Ok(1.2) // Medium congestion
        } else {
            Ok(1.5) // High congestion
        }
    }
    
    async fn calculate_execution_confidence(&self, opp: &ArbOpportunity, metrics: &LatencyMetrics) -> Result<f64> {
        let mut confidence = metrics.success_rate;
        
        // Adjust confidence based on recent performance
        if metrics.sample_count > 10 {
            let recent_trend = self.calculate_recent_performance_trend(&opp.strategy).await?;
            confidence *= recent_trend;
        }
        
        // Adjust for opportunity characteristics
        if opp.profit_pct > dec!(5.0) {
            confidence *= 1.1; // Higher profit = higher confidence
        }
        
        if opp.slippage_pct > dec!(0.5) {
            confidence *= 0.9; // High slippage = lower confidence
        }
        
        Ok(confidence.min(0.99).max(0.5))
    }
    
    async fn calculate_recent_performance_trend(&self, strategy: &StrategyType) -> Result<f64> {
        // In production, this would analyze recent execution results
        // For now, return a simulated trend
        
        let trend = 0.9 + (rand::random::<f64>() * 0.2); // 0.9 to 1.1
        Ok(trend)
    }
    
    async fn select_optimal_strategy(&self, opp: &ArbOpportunity, estimated_latency: u64) -> Result<ExecutionStrategy> {
        // Select execution strategy based on opportunity characteristics and latency requirements
        
        if estimated_latency < self.optimization_settings.fast_path_threshold && self.fast_path_enabled {
            // Use fast path for low-latency requirements
            Ok(ExecutionStrategy::FastPath {
                endpoint: self.get_optimal_endpoint().await?,
            })
        } else if opp.legs.len() > 2 || opp.requires_convert {
            // Use bundle for complex arbitrage
            Ok(ExecutionStrategy::Bundle {
                relay: self.select_optimal_relay().await?,
                tip: self.calculate_optimal_tip(opp).await?,
            })
        } else if self.adaptive_routing {
            // Use adaptive routing for standard cases
            Ok(ExecutionStrategy::Adaptive {
                routes: self.get_available_routes().await?,
            })
        } else {
            // Default to direct execution
            Ok(ExecutionStrategy::Direct {
                priority: self.calculate_priority(opp).await?,
            })
        }
    }
    
    async fn generate_fallback_plans(&self, opp: &ArbOpportunity, primary: &ExecutionStrategy) -> Result<Vec<ExecutionStrategy>> {
        let mut fallbacks = Vec::new();
        
        match primary {
            ExecutionStrategy::FastPath { .. } => {
                fallbacks.push(ExecutionStrategy::Direct { priority: 1 });
                fallbacks.push(ExecutionStrategy::Bundle {
                    relay: "flashbots".to_string(),
                    tip: 100000000000000000u64, // 0.1 MATIC
                });
            }
            ExecutionStrategy::Bundle { .. } => {
                fallbacks.push(ExecutionStrategy::Direct { priority: 2 });
                fallbacks.push(ExecutionStrategy::Adaptive {
                    routes: vec!["primary".to_string(), "secondary".to_string()],
                });
            }
            ExecutionStrategy::Direct { .. } => {
                fallbacks.push(ExecutionStrategy::Bundle {
                    relay: "flashbots".to_string(),
                    tip: 50000000000000000u64, // 0.05 MATIC
                });
            }
            ExecutionStrategy::Adaptive { .. } => {
                fallbacks.push(ExecutionStrategy::Direct { priority: 1 });
            }
        }
        
        Ok(fallbacks)
    }
    
    async fn get_optimal_endpoint(&self) -> Result<String> {
        // Select the fastest available endpoint
        let endpoints = vec![
            "https://polygon-rpc.com",
            "https://rpc.ankr.com/polygon",
            "https://polygonapi.terminet.io/rpc",
        ];
        
        // In production, this would measure actual latency to each endpoint
        // For now, return a random endpoint
        let endpoint = endpoints[rand::random::<usize>() % endpoints.len()];
        Ok(endpoint.to_string())
    }
    
    async fn select_optimal_relay(&self) -> Result<String> {
        let relays = vec![
            "flashbots",
            "bloxroute",
            "eden",
            "manifold",
        ];
        
        // Select relay based on current conditions and success rates
        let relay = relays[rand::random::<usize>() % relays.len()];
        Ok(relay.to_string())
    }
    
    async fn calculate_optimal_tip(&self, opp: &ArbOpportunity) -> u64 {
        // Calculate tip based on profit margin and urgency
        let base_tip = 100000000000000000u64; // 0.1 MATIC
        
        let profit_multiplier = if opp.profit_pct > dec!(5.0) {
            2.0
        } else if opp.profit_pct > dec!(2.0) {
            1.5
        } else {
            1.0
        };
        
        let urgency_multiplier = match opp.strategy {
            StrategyType::LatencySniping => 3.0,
            StrategyType::EndStageResolutionTiming => 2.0,
            _ => 1.0,
        };
        
        let final_tip = (base_tip as f64 * profit_multiplier * urgency_multiplier) as u64;
        
        // Cap tip at 1 MATIC
        final_tip.min(1000000000000000000u64)
    }
    
    async fn get_available_routes(&self) -> Result<Vec<String>> {
        Ok(vec![
            "primary".to_string(),
            "secondary".to_string(),
            "backup".to_string(),
        ])
    }
    
    async fn calculate_priority(&self, opp: &ArbOpportunity) -> u64 {
        // Calculate transaction priority based on opportunity characteristics
        let base_priority = 1000000000u64; // 1 gwei
        
        let profit_boost = (opp.profit_pct.to_string().parse::<f64>().unwrap_or(0.0) * 100000000.0) as u64;
        let urgency_boost = match opp.strategy {
            StrategyType::LatencySniping => 500000000,
            StrategyType::EndStageResolutionTiming => 300000000,
            _ => 0,
        };
        
        base_priority + profit_boost + urgency_boost
    }
    
    pub async fn record_execution_latency(&self, strategy: &StrategyType, latency_ms: u64, success: bool) {
        let mut latencies = self.execution_latencies.write().await;
        
        if let Some(metrics) = latencies.get_mut(strategy) {
            // Update running average
            let new_avg = (metrics.avg_latency * metrics.sample_count as f64 + latency_ms as f64) / (metrics.sample_count + 1) as f64;
            metrics.avg_latency = new_avg;
            
            // Update min/max
            metrics.min_latency = metrics.min_latency.min(latency_ms);
            metrics.max_latency = metrics.max_latency.max(latency_ms);
            
            // Update success rate
            let new_success_rate = (metrics.success_rate * metrics.sample_count as f64 + if success { 1.0 } else { 0.0 }) / (metrics.sample_count + 1) as f64;
            metrics.success_rate = new_success_rate;
            
            metrics.sample_count += 1;
            metrics.last_updated = Utc::now();
            
            // Recalculate percentiles periodically
            if metrics.sample_count % 100 == 0 {
                self.recalculate_percentiles(strategy).await;
            }
        }
    }
    
    async fn recalculate_percentiles(&self, strategy: &StrategyType) {
        // In production, this would calculate actual percentiles from historical data
        // For now, estimate based on average
        
        let mut latencies = self.execution_latencies.write().await;
        if let Some(metrics) = latencies.get_mut(strategy) {
            metrics.p95_latency = metrics.avg_latency * 1.5;
            metrics.p99_latency = metrics.avg_latency * 2.0;
        }
    }
    
    async fn start_network_monitoring(&self) {
        let network_latencies = self.network_latencies.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(30));
            
            loop {
                interval.tick().await;
                
                // Simulate network latency measurement
                let measurement = NetworkMeasurement {
                    timestamp: Utc::now(),
                    latency_ms: 15 + (rand::random::<u64>() % 40), // 15-55ms
                    endpoint: "primary".to_string(),
                    success: rand::random::<f64>() > 0.05, // 95% success rate
                };
                
                let mut latencies = network_latencies.write().await;
                latencies.push(measurement);
                
                // Keep only last 100 measurements
                if latencies.len() > 100 {
                    latencies.remove(0);
                }
                
                debug!("Network latency measurement completed");
            }
        });
    }
    
    async fn start_optimization_loop(&self) {
        let latencies = self.execution_latencies.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            
            loop {
                interval.tick().await;
                
                // Optimization tasks
                Self::optimize_execution_parameters(&latencies).await;
                Self::detect_performance_degradation(&latencies).await;
                
                debug!("Optimization loop completed");
            }
        });
    }
    
    async fn optimize_execution_parameters(latencies: &Arc<RwLock<HashMap<StrategyType, LatencyMetrics>>>) {
        // Analyze performance and adjust parameters
        let latencies_read = latencies.read().await;
        
        for (strategy, metrics) in latencies_read.iter() {
            if metrics.sample_count > 50 {
                let performance_score = metrics.success_rate / (metrics.avg_latency / 1000.0); // Success rate per second
                
                if performance_score < 0.5 {
                    warn!("Strategy {} showing poor performance: score={:.2}, latency={:.1}ms, success={:.1}%",
                          strategy, performance_score, metrics.avg_latency, metrics.success_rate);
                }
            }
        }
    }
    
    async fn detect_performance_degradation(latencies: &Arc<RwLock<HashMap<StrategyType, LatencyMetrics>>>) {
        // Detect if any strategies are performing poorly
        let latencies_read = latencies.read().await;
        
        for (strategy, metrics) in latencies_read.iter() {
            if metrics.success_rate < 0.8 && metrics.sample_count > 20 {
                error!("Strategy {} success rate degraded to {:.1}%", 
                       strategy, metrics.success_rate * 100.0);
            }
            
            if metrics.avg_latency > 200.0 && metrics.sample_count > 20 {
                warn!("Strategy {} latency increased to {:.1}ms", strategy, metrics.avg_latency);
            }
        }
    }
    
    pub async fn get_performance_summary(&self) -> HashMap<StrategyType, LatencyMetrics> {
        let latencies = self.execution_latencies.read().await;
        latencies.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_latency_optimizer_creation() {
        let optimizer = LatencyOptimizer::new();
        
        assert_eq!(optimizer.optimization_settings.max_acceptable_latency, 100);
        assert_eq!(optimizer.optimization_settings.fast_path_threshold, 30);
        assert!(optimizer.fast_path_enabled);
        assert!(optimizer.adaptive_routing);
    }
    
    #[tokio::test]
    async fn test_baseline_latency() {
        let optimizer = LatencyOptimizer::new();
        
        let latency = optimizer.get_baseline_latency(&StrategyType::LatencySniping);
        assert_eq!(latency, 15.0);
        
        let latency = optimizer.get_baseline_latency(&StrategyType::NegRiskConvert);
        assert_eq!(latency, 55.0);
    }
    
    #[tokio::test]
    async fn test_execution_plan_creation() {
        let mut optimizer = LatencyOptimizer::new();
        optimizer.initialize().await.unwrap();
        
        let opp = ArbOpportunity {
            id: uuid::Uuid::new_v4(),
            market_id: "test".to_string(),
            market_title: "Test Market".to_string(),
            strategy: StrategyType::SingleMarketArbitrage,
            details: "Test opportunity".to_string(),
            profit_pct: dec!(2.5),
            cost: dec!(1000),
            slippage_pct: dec!(0.2),
            liquidity_depth: dec!(50000),
            confidence: dec!(0.9),
            timestamp: Utc::now(),
            legs: vec![],
            requires_convert: false,
            bundle_txs: vec![],
        };
        
        let plan = optimizer.create_execution_plan(&opp).await.unwrap();
        assert!(plan.estimated_latency > 0);
        assert!(plan.confidence > 0.0);
    }
}
