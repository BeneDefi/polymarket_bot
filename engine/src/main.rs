mod types;
mod market;
mod strategies;
mod risk;
mod executor;
mod api;
mod mempool_monitor;
mod latency_optimizer;
mod monitoring;
mod backtesting;
mod polymarket;
mod websocket_handler;

use std::sync::Arc;
use tokio::sync::Mutex;
use chrono::Utc;
use tracing_subscriber;
use tracing::{info, error, warn};
use crate::types::{EngineState, ArbOpportunity, EngineConfig};
use crate::market::MarketManager;
use crate::executor::Executor;
use crate::api::{AppState, create_router};
use crate::strategies::StrategyManager;
use crate::risk::RiskEngine;
use crate::mempool_monitor::MempoolMonitor;
use crate::latency_optimizer::LatencyOptimizer;
use crate::monitoring::MonitoringSystem;
use crate::polymarket::PolymarketClient;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 0. Load Environment Variables
    dotenv::dotenv().ok();
    
    // 1. Initialize Logging
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    info!("🚀 STARTING_POLYARB_ENGINE_V4 - STATE-OF-THE-ART ARBITRAGE");

    // 2. Load Configuration
    let config = EngineConfig::from_env();
    info!("Configuration loaded - Execution mode: {:?}", 
          if config.dry_run { "Simulation" } else { "Live" });

    // 3. Initialize Core Components
    let engine_state = Arc::new(Mutex::new(EngineState {
        auto_execute: !config.dry_run,
        dry_run: config.dry_run,
        start_time: Utc::now(),
    }));
    
    // Initialize Polymarket client
    let mut polymarket_client = PolymarketClient::new(config.private_key.clone());
    if let Err(e) = polymarket_client.derive_api_credentials().await {
        warn!("Failed to derive Polymarket API credentials: {}", e);
    }
    let polymarket_client = Arc::new(polymarket_client);
    
    let market_manager = Arc::new(MarketManager::new(EngineConfig::from_env()?));
    let mut executor = Executor::new(config.clone());
    executor.initialize().await?;
    let executor = Arc::new(executor);
    
    let opportunities = Arc::new(Mutex::new(Vec::<ArbOpportunity>::new()));
    let risk_engine = Arc::new(RiskEngine::new());
    
    // 4. Initialize Advanced Components
    let mut mempool_monitor = MempoolMonitor::new(&config);
    mempool_monitor.start_monitoring().await?;
    let mempool_monitor = Arc::new(mempool_monitor);
    
    let mut latency_optimizer = LatencyOptimizer::new();
    latency_optimizer.initialize().await?;
    let latency_optimizer = Arc::new(latency_optimizer);
    
    let mut monitoring_system = MonitoringSystem::new();
    monitoring_system.initialize().await?;
    let monitoring_system = Arc::new(monitoring_system);

    let state = AppState {
        engine_state: engine_state.clone(),
        market_manager: market_manager.clone(),
        executor: executor.clone(),
        opportunities: opportunities.clone(),
        risk_engine: risk_engine.clone(),
        mempool_monitor: mempool_monitor.clone(),
        latency_optimizer: latency_optimizer.clone(),
        monitoring_system: monitoring_system.clone(),
    };

    // 5. Start API Server (VPS)
    let app = create_router(state.clone());
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3001").await?;
    info!("🌐 API_SERVER_LIVE: Listening on 0.0.0.0:3001");

    // 6. Background Execution Loop (The "Heart")
    let loop_state = state.clone();
    let loop_risk = risk_engine.clone();
    let loop_mempool = mempool_monitor.clone();
    let loop_latency = latency_optimizer.clone();
    let loop_monitoring = monitoring_system.clone();
    
    tokio::spawn(async move {
        info!("💓 DETECTION_ENGINE_STARTED - 9 Sophisticated Strategies Active");
        let mut iteration_count = 0u64;
        
        loop {
            iteration_count += 1;
            let loop_start = std::time::Instant::now();
            
            // A. Sync Market Data
            if let Err(e) = loop_state.market_manager.sync_markets().await {
                error!("Market sync failed: {}", e);
            }

            // B. Get Real-time Data
            let pending_txs = loop_mempool.get_recent_large_transactions(50).await;
            let mempool_stats = loop_mempool.analyze_mempool_congestion().await;
            
            // C. Scan for Opportunities (All 9 Strategies)
            let mut current_opps = Vec::new();
            for market in loop_state.market_manager.markets.iter() {
                let found = StrategyManager::scan_market(
                    market.value(), 
                    &pending_txs, 
                    &[] // TODO: Add sentiment signals
                );
                
                // Record opportunities for monitoring
                for opp in &found {
                    loop_monitoring.record_opportunity(opp).await;
                }
                
                current_opps.extend(found);
            }
            
            // D. Advanced Risk Validation & Execution
            let auto_execute = {
                let state = loop_state.engine_state.lock().await;
                state.auto_execute && !state.dry_run
            };
            
            for opp in &current_opps {
                let market = match loop_state.market_manager.markets.get(&opp.market_id) {
                    Some(m) => m,
                    None => continue,
                };
                
                // VALIDATE: Comprehensive risk checks
                match loop_risk.validate_opportunity(opp, market.value()) {
                    Ok(validation) => {
                        // Create execution plan with latency optimization
                        if let Ok(execution_plan) = loop_latency.create_execution_plan(opp).await {
                            if auto_execute && validation.is_valid {
                                // EXECUTE: Production-grade pipeline with MEV protection
                                let execution_start = std::time::Instant::now();
                                
                                match loop_state.executor.execute(opp.clone()).await {
                                    Ok(record) => {
                                        let execution_latency = execution_start.elapsed().as_millis() as u64;
                                        
                                        // Record execution for monitoring
                                        loop_monitoring.record_execution(&record, opp).await;
                                        
                                        // Update latency metrics
                                        loop_latency.record_execution_latency(
                                            &opp.strategy, 
                                            execution_latency, 
                                            record.status == crate::types::ExecutionStatus::Filled
                                        ).await;
                                        
                                        // Record execution for risk engine
                                        loop_risk.record_execution(
                                            &opp.market_id,
                                            opp.cost,
                                            record.status == crate::types::ExecutionStatus::Filled
                                        );
                                        
                                        info!("✅ EXECUTION_SUCCESS: {} - {}ms - {}", 
                                              opp.strategy, execution_latency, record.status);
                                    }
                                    Err(e) => {
                                        error!("❌ EXECUTION_FAILED: {} - {}", opp.strategy, e);
                                        
                                        // Record failure for risk tracking
                                        loop_risk.record_execution(
                                            &opp.market_id,
                                            opp.cost,
                                            false
                                        );
                                    }
                                }
                            }
                        } else {
                            warn!("⚠️ EXECUTION_PLAN_FAILED: {}", opp.strategy);
                        }
                    }
                    Err(e) => {
                        // Risk validation failed - record for monitoring
                        warn!("🛡️ RISK_CHECK_FAILED: {} - {}", opp.strategy, e);
                    }
                }
            }

            // E. Update State for Frontend
            {
                let mut opps_lock = loop_state.opportunities.lock().await;
                *opps_lock = current_opps;
            }
            
            // F. Periodic System Health Check
            if iteration_count % 120 == 0 { // Every minute (120 * 500ms)
                let health_status = loop_monitoring.get_health_status().await;
                let metrics = loop_monitoring.get_metrics_summary().await;
                
                info!("📊 SYSTEM_HEALTH: {} - Total Trades: {} - Success Rate: {:.1}% - PnL: ${}",
                      health_status,
                      metrics.executed_trades,
                      (metrics.successful_trades as f64 / metrics.executed_trades as f64) * 100.0,
                      metrics.total_profit);
                
                // Check daily limits
                if let Err(e) = loop_risk.check_daily_limits() {
                    error!("🚨 DAILY_LIMIT_EXCEEDED: {}", e);
                    
                    // Auto-disable trading on critical risk breaches
                    let mut state = loop_state.engine_state.lock().await;
                    state.auto_execute = false;
                    warn!("⛔ AUTO_EXECUTION_DISABLED: Risk limits exceeded");
                }
            }

            // G. Adaptive Loop Timing
            let loop_duration = loop_start.elapsed();
            let base_interval = tokio::time::Duration::from_millis(500);
            
            // Adjust interval based on system load and mempool congestion
            let adjusted_interval = if mempool_stats.congestion_level == crate::mempool_monitor::CongestionLevel::High {
                tokio::time::Duration::from_millis(200) // Faster during high congestion
            } else if loop_duration > base_interval {
                tokio::time::Duration::from_millis(300) // Slower if system is overloaded
            } else {
                base_interval
            };

            tokio::time::sleep(adjusted_interval).await;
        }
    });
    
    // 7. Start Background Tasks
    // Cleanup tasks, monitoring, etc.
    let cleanup_executor = executor.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(300)); // Every 5 minutes
        
        loop {
            interval.tick().await;
            cleanup_executor.cleanup_old_bundles().await;
        }
    });

    // 8. Run the API server
    info!("🎯 POLYARB_ENGINE_READY - All systems operational");
    axum::serve(listener, app).await?;
    
    Ok(())
}
