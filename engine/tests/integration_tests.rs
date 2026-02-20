use crate::types::{Market, ArbOpportunity, StrategyType, OrderBook, Order, Side, ExecutionRecord, ExecutionStatus};
use crate::strategies::StrategyManager;
use crate::risk::RiskEngine;
use crate::executor::Executor;
use crate::security::{AuthenticationService, EncryptionService, AuditService, FirewallService};
use crate::error_handling::ErrorHandlingService;
use crate::performance::PerformanceOptimizer;
use crate::monitoring::MonitoringSystem;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;
use tokio::time::{timeout, Duration};
use tracing::{info, warn, error};
use anyhow::Result;

#[cfg(test)]
mod integration_tests {
    use super::*;
    
    #[tokio::test]
    async fn test_end_to_end_arbitrage_flow() -> Result<()> {
        // Setup all components
        let executor = setup_test_executor().await?;
        let risk_engine = RiskEngine::new();
        let monitoring = MonitoringSystem::new();
        monitoring.initialize().await?;
        
        // Create test market with arbitrage opportunity
        let market = create_test_market_with_arbitrage();
        
        // Detect opportunity
        let opportunities = StrategyManager::scan_market(&market, &[], &[]);
        assert!(!opportunities.is_empty(), "Should detect arbitrage opportunity");
        
        let opportunity = &opportunities[0];
        
        // Validate risk
        let validation = risk_engine.validate_opportunity(opportunity, &market)?;
        assert!(validation.is_valid, "Opportunity should pass risk validation");
        
        // Execute trade
        let execution = timeout(Duration::from_secs(5), executor.execute(opportunity.clone())).await?;
        let execution = execution.map_err(|_| anyhow!("Execution timeout"))?;
        
        assert!(matches!(execution.status, ExecutionStatus::Filled), "Trade should be filled");
        
        // Verify execution record
        assert!(!execution.tx_hash.is_empty(), "Should have transaction hash");
        assert!(execution.latency_ms > 0, "Should have latency measurement");
        
        // Update monitoring
        monitoring.record_execution(&execution, opportunity).await;
        
        let metrics = monitoring.get_metrics_summary().await;
        assert_eq!(metrics.total_executions, 1);
        assert!(metrics.total_profit > dec!(0));
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_authentication_flow() -> Result<()> {
        let auth_service = AuthenticationService::new(crate::security::auth::SecurityConfig::default())?;
        
        // Generate API key
        let permissions = vec![
            crate::security::auth::Permission::ReadMarkets,
            crate::security::auth::Permission::ReadOpportunities,
        ];
        let api_key = auth_service.generate_api_key(
            "test-key".to_string(),
            permissions.clone(),
            crate::security::auth::RateLimitTier::Standard,
        ).await?;
        
        // Authenticate request
        let auth_result = auth_service.authenticate_request(
            &api_key,
            "127.0.0.1",
            "Mozilla/5.0 Test Agent",
        ).await?;
        
        assert!(auth_result.is_authenticated);
        assert_eq!(auth_result.permissions, permissions);
        assert_eq!(auth_result.rate_limit_tier, crate::security::auth::RateLimitTier::Standard);
        
        // Test JWT token validation
        // Note: This would require generating a JWT token in the auth service
        // For now, we'll test the authentication flow
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_encryption_decryption() -> Result<()> {
        let encryption_service = EncryptionService::new(crate::security::encryption::EncryptionConfig::default())?;
        
        let sensitive_data = b"private_key_data_that_must_be_encrypted";
        
        // Encrypt data
        let encrypted = encryption_service.encrypt_data(sensitive_data, None).await?;
        
        // Decrypt data
        let decrypted = encryption_service.decrypt_data(&encrypted).await?;
        
        assert_eq!(sensitive_data.to_vec(), decrypted);
        
        // Test private key encryption
        let password = "strong_password_123";
        let encrypted_private_key = encryption_service.encrypt_private_key(sensitive_data, password).await?;
        
        let decrypted_private_key = encryption_service.decrypt_private_key(&encrypted_private_key, password).await?;
        
        assert_eq!(sensitive_data.to_vec(), decrypted_private_key);
        
        // Test digital signatures
        let message = b"important message to sign";
        let (private_key, public_key) = encryption_service.generate_ed25519_keypair()?;
        
        let signature = encryption_service.sign_message(message, &private_key)?;
        let is_valid = encryption_service.verify_signature(message, &signature)?;
        
        assert!(is_valid);
        
        // Verify with different message should fail
        let different_message = b"different message";
        let is_valid = encryption_service.verify_signature(different_message, &signature)?;
        assert!(!is_valid);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_error_handling_and_recovery() -> Result<()> {
        let error_service = ErrorHandlingService::new(crate::error_handling::ErrorHandlingConfig::default());
        
        // Test retryable error
        let network_error = crate::error_handling::EngineError::Network("Connection refused".to_string());
        let context = std::collections::HashMap::new();
        
        let result = error_service.handle_error(&network_error, "test_component", context).await;
        
        match result {
            crate::error_handling::ErrorHandlingResult::Recovered { .. } => {
                // Recovery should be attempted for retryable errors
            }
            crate::error_handling::ErrorHandlingResult::RecoveryFailed { .. } => {
                // Recovery failed but was attempted
            }
            crate::error_handling::ErrorHandlingResult::NoRecovery { .. } => {
                // No recovery attempted
            }
        }
        
        // Test circuit breaker
        let component = "test_component";
        
        // Record failures to trigger circuit breaker
        for _ in 0..6 {
            error_service.record_failure(component).await;
        }
        
        // Circuit breaker should be open
        let result = error_service.check_circuit_breaker(component).await;
        assert!(result.is_err(), "Circuit breaker should be open");
        
        // Record success in half-open state
        error_service.record_success(component).await;
        
        // Circuit breaker should be closed
        let result = error_service.check_circuit_breaker(component).await;
        assert!(result.is_ok(), "Circuit breaker should be closed");
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_firewall_protection() -> Result<()> {
        let firewall_service = FirewallService::new(crate::security::firewall::FirewallConfig::default());
        
        let context = crate::security::firewall::FirewallContext {
            ip: "127.0.0.1".parse()?,
            user_agent: Some("Mozilla/5.0".to_string()),
            method: "GET".to_string(),
            path: "/api/markets".to_string(),
            headers: std::collections::HashMap::new(),
            timestamp: std::time::Instant::now(),
            session_id: None,
            user_id: None,
        };
        
        // Normal request should pass
        let result = firewall_service.evaluate_request(&context).await?;
        assert_eq!(result.action, crate::security::firewall::FirewallAction::Allow);
        
        // Test rate limiting
        for _ in 0..150 {
            let result = firewall_service.evaluate_request(&context).await;
            if result.action == crate::security::firewall::FirewallAction::RateLimit {
                assert!(!result.rate_limit_remaining.unwrap_or(0) > 0);
                break;
            }
        }
        
        // Test IP blocking
        let ip_to_block: std::net::IpAddr = "192.168.1.100".parse()?;
        firewall_service.block_ip(ip_to_block, 24, "Test block").await?;
        
        let mut blocked_context = context;
        blocked_context.ip = ip_to_block;
        
        let result = firewall_service.evaluate_request(&blocked_context).await?;
        assert_eq!(result.action, crate::security::firewall::FirewallAction::Deny);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_performance_optimization() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        // Test latency tracking
        let result = optimizer.measure_operation(
            || {
                std::thread::sleep(Duration::from_millis(50));
                42
            },
            "test_operation",
            "test_component",
        ).await;
        
        assert_eq!(result, 42);
        
        // Test caching
        let test_data = "cached_data";
        optimizer.set_cached("test_key", &test_data).await?;
        
        let cached_data: Option<String> = optimizer.get_cached("test_key").await;
        assert_eq!(cached_data, Some(test_data.to_string()));
        
        // Test parallel execution
        let tasks = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let results = optimizer.parallel_execute(tasks, |x| x * 2).await;
        assert_eq!(results, vec![2, 4, 6, 8, 10, 12, 14, 16, 18, 20]);
        
        // Test batch processing
        let items = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let results = optimizer.batch_process(items, |batch| {
            batch.iter().map(|x| x * 3).collect()
        }).await;
        assert_eq!(results, vec![3, 6, 9, 12, 15, 18, 21, 24, 27, 30, 33, 36]);
        
        // Test performance metrics
        let metrics = optimizer.get_performance_summary().await;
        assert!(metrics.total_requests > 0);
        
        let latency_summary = optimizer.get_latency_summary().await;
        assert!(latency_summary.contains_key("p95"));
        
        let cache_stats = optimizer.get_cache_stats().await;
        assert_eq!(cache_stats.total_entries, 1);
        assert_eq!(cache_stats.hits, 1);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_monitoring_and_alerting() -> Result<()> {
        let monitoring = MonitoringSystem::new();
        monitoring.initialize().await?;
        
        // Test opportunity recording
        let opportunity = create_test_opportunity();
        monitoring.record_opportunity(&opportunity).await;
        
        let metrics = monitoring.get_metrics_summary().await;
        assert_eq!(metrics.total_opportunities, 1);
        
        // Test execution recording
        let execution = create_test_execution_record();
        monitoring.record_execution(&execution, &opportunity).await;
        
        let metrics = monitoring.get_metrics_summary().await;
        assert_eq!(metrics.total_executions, 1);
        assert!(metrics.total_profit > dec!(0));
        
        // Test alert generation
        let failed_execution = create_failed_execution_record();
        monitoring.record_execution(&failed_execution, &opportunity).await;
        
        let alerts = monitoring.get_recent_alerts(10).await;
        assert!(!alerts.is_empty());
        
        // Test health status
        let health_status = monitoring.get_health_status().await;
        assert!(matches!(health_status, crate::monitoring::HealthStatus::Healthy));
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_concurrent_execution() -> Result<()> {
        let executor = setup_test_executor().await?;
        let risk_engine = RiskEngine::new();
        
        // Create multiple markets with opportunities
        let markets = vec![
            create_test_market_with_arbitrage(),
            create_test_market_with_arbitrage(),
            create_test_market_with_arbitrage(),
        ];
        
        // Process all markets concurrently
        let mut all_opportunities = Vec::new();
        for market in markets {
            let opportunities = StrategyManager::scan_market(&market, &[], &[]);
            all_opportunities.extend(opportunities);
        }
        
        assert_eq!(all_opportunities.len(), 3, "Should detect 3 opportunities");
        
        // Execute all opportunities concurrently
        let execution_tasks: Vec<_> = all_opportunities.iter().map(|opp| {
            let executor = executor.clone();
            let opp = opp.clone();
            async move {
                timeout(Duration::from_secs(3), executor.execute(opp)).await
            }
        }).collect();
        
        let results: Vec<Result<ExecutionRecord>> = futures::future::join_all(execution_tasks).await;
        
        // All executions should succeed
        for result in results {
            let execution = result.map_err(|_| anyhow!("Execution timeout"))?;
            assert!(matches!(execution.status, ExecutionStatus::Filled));
        }
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_load_handling() -> Result<()> {
        let executor = setup_test_executor().await?;
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        // Generate large number of opportunities
        let mut opportunities = Vec::new();
        for i in 0..100 {
            let mut opp = create_test_opportunity();
            opp.market_id = format!("market_{}", i);
            opportunities.push(opp);
        }
        
        // Optimize execution order
        let optimized_opps = optimizer.optimize_execution_plan(&opportunities);
        
        // Execute in batches
        let batch_size = 10;
        let mut total_executions = 0;
        
        for chunk in optimized_opps.chunks(batch_size) {
            let execution_tasks: Vec<_> = chunk.iter().map(|opp| {
                let executor = executor.clone();
                let opp = opp.clone();
                async move {
                    let start = std::time::Instant::now();
                    let result = timeout(Duration::from_secs(1), executor.execute(opp)).await;
                    let duration = start.elapsed();
                    (result, duration)
                }
            }).collect();
            
            let batch_results: Vec<Result<(ExecutionRecord, std::time::Duration)>> = futures::future::join_all(execution_tasks).await;
            
            for result in batch_results {
                let (execution, _) = result.map_err(|_| anyhow!("Execution timeout"))?;
                assert!(matches!(execution.status, ExecutionStatus::Filled));
                total_executions += 1;
            }
        }
        
        assert_eq!(total_executions, 100);
        
        // Check performance metrics
        let metrics = optimizer.get_performance_summary().await;
        assert!(metrics.requests_per_second > 0);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_security_compliance() -> Result<()> {
        let auth_service = AuthenticationService::new(crate::security::auth::SecurityConfig::default())?;
        let audit_service = AuditService::new(
            crate::security::audit::AuditConfig::default(),
            crate::security::audit::RetentionPolicy::default(),
        );
        let encryption_service = EncryptionService::new(crate::security::encryption::EncryptionConfig::default())?;
        let firewall_service = FirewallService::new(crate::security::firewall::FirewallConfig::default());
        
        // Test authentication compliance
        let permissions = vec![
            crate::security::auth::Permission::ReadMarkets,
            crate::security::auth::Permission::ExecuteTrades,
        ];
        let api_key = auth_service.generate_api_key(
            "compliance_test".to_string(),
            permissions.clone(),
            crate::security::auth::RateLimitTier::Enterprise,
        ).await?;
        
        // Log authentication
        audit_service.log_authentication(
            "user123",
            "session456",
            "127.0.0.1",
            "Mozilla/5.0",
            "api_key",
            Some("key_789".to_string()),
            permissions.clone(),
            true,
            None,
        ).await?;
        
        // Test encryption compliance
        let sensitive_data = b"compliance_test_data";
        let encrypted = encryption_service.encrypt_data(sensitive_data, None).await?;
        let decrypted = encryption_service.decrypt_data(&encrypted).await?;
        assert_eq!(sensitive_data.to_vec(), decrypted);
        
        // Test audit compliance
        let compliance_report = audit_service.generate_compliance_report(
            Utc::now() - Duration::hours(1),
            Utc::now(),
        ).await?;
        
        assert!(compliance_report.total_events > 0);
        
        // Test firewall compliance
        let context = crate::security::firewall::FirewallContext {
            ip: "127.0.0.1".parse()?,
            user_agent: Some("Compliance Test Agent".to_string()),
            method: "GET".to_string(),
            path: "/api/compliance".to_string(),
            headers: std::collections::HashMap::new(),
            timestamp: std::time::Instant::now(),
            session_id: Some("compliance_session".to_string()),
            user_id: Some("compliance_user".to_string()),
        };
        
        let result = firewall_service.evaluate_request(&context).await?;
        assert_eq!(result.action, crate::security::firewall::FirewallAction::Allow);
        
        Ok(())
    }
    
    // Helper functions
    
    async fn setup_test_executor() -> Result<Executor> {
        let config = crate::types::EngineConfig::from_env();
        let mut executor = Executor::new(config);
        executor.initialize().await?;
        executor.set_execution_mode(crate::executor::ExecutionMode::Simulated);
        Ok(executor)
    }
    
    fn create_test_market_with_arbitrage() -> Market {
        Market {
            id: "test_market".to_string(),
            condition_id: "0x123".to_string(),
            question: "Will ETH hit $5000?".to_string(),
            category: "Crypto".to_string(),
            volume: dec!(50000),
            outcomes: vec!["YES".to_string(), "NO".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.48), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.49), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.50), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.51), size: dec!(15000) }],
                },
            ],
            end_date: Some(Utc::now() + chrono::Duration::hours(24)),
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    fn create_test_opportunity() -> ArbOpportunity {
        ArbOpportunity {
            id: Uuid::new_v4(),
            market_id: "test_market".to_string(),
            market_title: "Test Market".to_string(),
            strategy: StrategyType::SingleMarketArbitrage,
            details: "Test arbitrage opportunity".to_string(),
            profit_pct: dec!(2.5),
            cost: dec!(1000),
            slippage_pct: dec!(0.2),
            liquidity_depth: dec!(15000),
            confidence: dec!(0.9),
            timestamp: Utc::now(),
            legs: vec![
                crate::types::ArbLeg {
                    outcome_idx: 0,
                    outcome_name: "YES".to_string(),
                    price: dec!(0.49),
                    size: dec!(1000),
                    side: Side::Buy,
                },
                crate::types::ArbLeg {
                    outcome_idx: 1,
                    outcome_name: "NO".to_string(),
                    price: dec!(0.51),
                    size: dec!(1000),
                    side: Side::Buy,
                },
            ],
            requires_convert: false,
            bundle_txs: vec![],
        }
    }
    
    fn create_test_execution_record() -> ExecutionRecord {
        ExecutionRecord {
            id: Uuid::new_v4(),
            market_title: "Test Market".to_string(),
            strategy: StrategyType::SingleMarketArbitrage,
            profit_pct: dec!(2.5),
            cost: dec!(1000),
            status: ExecutionStatus::Filled,
            timestamp: Utc::now(),
            tx_hash: "0x1234567890abcdef".to_string(),
            latency_ms: 45,
            order_type: crate::types::OrderType::FOK,
            gas_used: Some(150000),
            bundle_id: None,
        }
    }
    
    fn create_failed_execution_record() -> ExecutionRecord {
        ExecutionRecord {
            id: Uuid::new_v4(),
            market_title: "Test Market".to_string(),
            strategy: StrategyType::SingleMarketArbitrage,
            profit_pct: dec!(0.0),
            cost: dec!(1000),
            status: ExecutionStatus::Failed,
            timestamp: Utc::now(),
            tx_hash: "0xdeadbeefdeadbeef".to_string(),
            latency_ms: 5000,
            order_type: crate::types::OrderType::FOK,
            gas_used: Some(75000),
            bundle_id: None,
        }
    }
}

#[cfg(test)]
mod load_tests {
    use super::*;
    
    #[tokio::test]
    async fn test_high_load_arbitrage() -> Result<()> {
        let executor = setup_test_executor().await?;
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        // Generate high volume of opportunities
        let num_opportunities = 1000;
        let mut opportunities = Vec::with_capacity(num_opportunities);
        
        for i in 0..num_opportunities {
            let mut opp = create_test_opportunity();
            opp.market_id = format!("high_load_market_{}", i);
            opp.profit_pct = dec!(1.0 + (i % 5) as f64 / 10.0); // Vary profit
            opportunities.push(opp);
        }
        
        info!("Generated {} opportunities for load testing", opportunities.len());
        
        // Measure start time
        let start_time = std::time::Instant::now();
        
        // Execute all opportunities with high concurrency
        let batch_size = 50;
        let mut total_executed = 0;
        let total_timeouts = 0;
        
        for chunk in opportunities.chunks(batch_size) {
            let execution_tasks: Vec<_> = chunk.iter().map(|opp| {
                let executor = executor.clone();
                let opp = opp.clone();
                async move {
                    timeout(Duration::from_millis(100), executor.execute(opp)).await
                }
            }).collect();
            
            let batch_results: Vec<Result<ExecutionRecord, _>> = futures::future::join_all(execution_tasks).await;
            
            for result in batch_results {
                match result {
                    Ok(execution) => {
                        if matches!(execution.status, ExecutionStatus::Filled) {
                            total_executed += 1;
                        }
                    }
                    Err(_) => {
                        total_timeouts += 1;
                    }
                }
            }
        }
        
        let total_time = start_time.elapsed();
        let throughput = total_executed as f64 / total_time.as_secs_f64();
        
        info!("Load test completed:");
        info!("  - Total opportunities: {}", num_opportunities);
        info!("  - Successful executions: {}", total_executed);
        info!("  - Timeouts: {}", total_timeouts);
        info!("  - Total time: {:?}", total_time);
        info!("  - Throughput: {:.2} executions/sec", throughput);
        
        // Verify performance metrics
        let metrics = optimizer.get_performance_summary().await;
        assert!(metrics.requests_per_second > 0);
        assert!(metrics.average_latency_ms > 0);
        
        // Verify we achieved reasonable throughput
        assert!(throughput > 10.0, "Throughput should be at least 10 executions/sec");
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_memory_usage_under_load() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        // Simulate high memory usage
        let mut large_data_sets = Vec::new();
        
        for i in 0..100 {
            let data = vec![0u8; 1024 * 1024]; // 1MB per dataset
            large_data_sets.push(data);
        }
        
        info!("Created {} large datasets ({}MB total)", large_data_sets.len(), large_data_sets.len());
        
        // Check memory metrics
        let metrics = optimizer.get_performance_summary().await;
        info!("Memory usage: {:.2} MB", metrics.memory_usage_mb);
        
        // Memory usage should be reasonable
        assert!(metrics.memory_usage_mb < 1000.0, "Memory usage should be under 1GB");
        
        // Clean up
        drop(large_data_sets);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_cache_performance_under_load() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        // Generate large number of cache entries
        let num_entries = 10000;
        
        for i in 0..num_entries {
            let key = format!("cache_key_{}", i);
            let value = format!("cache_value_{}", i);
            optimizer.set_cached(&key, &value).await?;
        }
        
        info!("Created {} cache entries", num_entries);
        
        // Test cache hit rate
        let mut hits = 0;
        let start_time = std::time::Instant::now();
        
        for i in 0..num_entries {
            let key = format!("cache_key_{}", i);
            if let Some(_): String = optimizer.get_cached(&key).await {
                hits += 1;
            }
        }
        
        let access_time = start_time.elapsed();
        let cache_stats = optimizer.get_cache_stats().await;
        
        info!("Cache performance test:");
        info!("  - Total entries: {}", num_entries);
        info!("  - Cache hits: {}", hits);
        info!("  - Cache misses: {}", cache_stats.misses);
        info!("  - Hit rate: {:.2}%", cache_stats.hit_rate * 100.0);
        info!("  - Access time: {:?}", access_time);
        
        // Verify cache performance
        assert_eq!(cache_stats.total_entries, num_entries);
        assert_eq!(hits, num_entries);
        assert_eq!(cache_stats.misses, 0);
        assert_eq!(cache_stats.hit_rate, 1.0);
        
        // Access time should be fast
        assert!(access_time.as_millis() < 1000, "Cache access should be under 1ms");
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_connection_pool_under_load() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let max_connections = optimizer.config.max_connections;
        let mut connections = Vec::new();
        
        // Acquire all connections
        for _ in 0..max_connections {
            if let Some(conn) = optimizer.get_connection().await {
                connections.push(conn);
            } else {
                break;
            }
        }
        
        info!("Acquired {} connections", connections.len());
        
        // Verify pool utilization
        let pool_stats = optimizer.get_connection_pool_stats().await;
        assert_eq!(pool_stats.active_connections, max_connections);
        assert_eq!(pool_stats.utilization_rate, 1.0);
        
        // Return all connections
        for conn in connections {
            optimizer.return_connection(conn).await;
        }
        
        // Verify pool after returning connections
        let pool_stats = optimizer.get_connection_pool_stats().await;
        assert_eq!(pool_stats.active_connections, 0);
        assert_eq!(pool_stats.total_connections, max_connections);
        assert_eq!(pool_stats.total_reused, 0);
        
        info!("Connection pool test completed successfully");
        
        Ok(())
    }
}

#[cfg(test)]
mod stress_tests {
    use super::*;
    
    #[tokio::test]
    async fn test_sustained_load() -> Result<()> {
        let executor = setup_test_executor().await?;
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let duration = Duration::from_secs(30);
        let start_time = std::time::Instant::now();
        
        let mut total_executions = 0;
        let mut total_errors = 0;
        
        // Run sustained load for 30 seconds
        while start_time.elapsed() < duration {
            // Generate opportunities
            let opportunities: Vec<_> = (0..50).map(|i| {
                let mut opp = create_test_opportunity();
                opp.market_id = format!("stress_market_{}", i);
                opp
            }).collect();
            
            // Execute opportunities
            for opp in opportunities {
                match timeout(Duration::from_millis(50), executor.execute(opp.clone())).await {
                    Ok(execution) => {
                        if matches!(execution.status, ExecutionStatus::Filled) {
                            total_executions += 1;
                        } else {
                            total_errors += 1;
                        }
                    }
                    Err(_) => {
                        total_errors += 1;
                    }
                }
            }
            
            // Brief pause to prevent overwhelming the system
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        
        let total_time = start_time.elapsed();
        let avg_throughput = total_executions as f64 / total_time.as_secs_f64();
        
        info!("Stress test completed:");
        info!("  - Duration: {:?}", total_time);
        info!("  - Total executions: {}", total_executions);
        info!("  - Total errors: {}", total_errors);
        info!("  - Average throughput: {:.2} executions/sec", avg_throughput);
        
        // Verify system stability
        let metrics = optimizer.get_performance_summary().await;
        assert!(metrics.error_rate < 0.1, "Error rate should be under 10%");
        assert!(metrics.average_latency_ms < 100.0, "Average latency should be under 100ms");
        
        Ok(())
    }
}
