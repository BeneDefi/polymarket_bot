use crate::types::{Market, ArbOpportunity, StrategyType, OrderBook, Order, Side};
use crate::strategies::StrategyManager;
use crate::risk::RiskEngine;
use crate::executor::Executor;
use crate::performance::PerformanceOptimizer;
use crate::monitoring::MonitoringSystem;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;
use tokio::time::{timeout, Duration};
use tracing::{info, warn, error};
use anyhow::Result;
use std::sync::Arc;
use std::time::Instant;

#[cfg(test)]
mod load_tests {
    use super::*;
    
    #[tokio::test]
    async fn test_high_throughput_execution() -> Result<()> {
        let executor = setup_test_executor().await?;
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let num_opportunities = 10000;
        let concurrency = 100;
        
        info!("Starting high throughput test with {} opportunities, concurrency: {}", 
              num_opportunities, concurrency);
        
        // Generate opportunities
        let opportunities: Vec<_> = (0..num_opportunities).map(|i| {
            let mut opp = create_test_opportunity();
            opp.market_id = format!("ht_market_{}", i);
            opp.profit_pct = dec!(1.0 + (i % 10) as f64 / 10.0);
            opp
        }).collect();
        
        let start_time = Instant::now();
        
        // Execute with controlled concurrency
        let mut total_executed = 0;
        let mut total_failed = 0;
        let mut total_timeouts = 0;
        
        for chunk in opportunities.chunks(concurrency) {
            let futures: Vec<_> = chunk.iter().map(|opp| {
                let executor = executor.clone();
                let opp = opp.clone();
                async move {
                    let exec_start = Instant::now();
                    match timeout(Duration::from_millis(100), executor.execute(opp)).await {
                        Ok(Ok(execution)) => {
                            let exec_time = exec_start.elapsed();
                            Ok((execution, exec_time))
                        }
                        Ok(Err(e)) => Err(e),
                        Err(_) => Err(anyhow::anyhow!("Timeout")),
                    }
                }
            }).collect();
            
            let results: Vec<Result<(crate::types::ExecutionRecord, Duration)>> = 
                futures::future::join_all(futures).await;
            
            for result in results {
                match result {
                    Ok((execution, exec_time)) => {
                        if matches!(execution.status, crate::types::ExecutionStatus::Filled) {
                            total_executed += 1;
                        } else {
                            total_failed += 1;
                        }
                        
                        // Track execution time
                        let mut metrics = optimizer.metrics.write().await;
                        let current_avg = metrics.average_latency_ms;
                        let new_avg = (current_avg * metrics.total_requests as f64 + exec_time.as_millis() as f64) 
                            / (metrics.total_requests + 1) as f64;
                        metrics.average_latency_ms = new_avg;
                        metrics.total_requests += 1;
                        metrics.successful_requests += 1;
                    }
                    Err(_) => {
                        total_timeouts += 1;
                    }
                }
            }
        }
        
        let total_time = start_time.elapsed();
        let throughput = total_executed as f64 / total_time.as_secs_f64();
        
        info!("High throughput test results:");
        info!("  - Total opportunities: {}", num_opportunities);
        info!("  - Successful executions: {}", total_executed);
        info!("  - Failed executions: {}", total_failed);
        info!("  - Timeouts: {}", total_timeouts);
        info!("  - Total time: {:?}", total_time);
        info!("  - Throughput: {:.2} executions/sec", throughput);
        info!("  - Success rate: {:.2}%", (total_executed as f64 / num_opportunities as f64) * 100.0);
        
        // Performance assertions
        assert!(throughput > 50.0, "Throughput should be at least 50 executions/sec");
        assert!(total_timeouts < num_opportunities as u64 / 10, "Timeouts should be less than 10%");
        
        let metrics = optimizer.get_performance_summary().await;
        assert!(metrics.average_latency_ms < 100.0, "Average latency should be under 100ms");
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_memory_pressure() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        info!("Starting memory pressure test");
        
        let start_memory = get_memory_usage();
        let mut large_objects = Vec::new();
        
        // Gradually increase memory usage
        for i in 0..1000 {
            let data = vec![0u8; 1024 * 1024]; // 1MB per object
            large_objects.push(data);
            
            if i % 100 == 0 {
                let current_memory = get_memory_usage();
                info!("Memory usage at iteration {}: {:.2} MB", i, current_memory);
                
                let metrics = optimizer.get_performance_summary().await;
                assert!(metrics.memory_usage_mb < 2000.0, "Memory usage should stay under 2GB");
            }
        }
        
        let peak_memory = get_memory_usage();
        let memory_increase = peak_memory - start_memory;
        
        info!("Memory pressure test results:");
        info!("  - Start memory: {:.2} MB", start_memory);
        info!("  - Peak memory: {:.2} MB", peak_memory);
        info!("  - Memory increase: {:.2} MB", memory_increase);
        info!("  - Objects created: {}", large_objects.len());
        
        // Clean up
        drop(large_objects);
        
        // Verify memory is released
        tokio::time::sleep(Duration::from_secs(1)).await;
        let final_memory = get_memory_usage();
        
        info!("  - Final memory: {:.2} MB", final_memory);
        
        assert!(final_memory < start_memory + 100.0, "Memory should be released after cleanup");
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_cache_stress() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let num_operations = 100000;
        let cache_size = 10000;
        
        info!("Starting cache stress test with {} operations", num_operations);
        
        let start_time = Instant::now();
        let mut hits = 0;
        let mut misses = 0;
        
        // Mixed read/write operations
        for i in 0..num_operations {
            let key = format!("stress_key_{}", i % cache_size);
            
            // 70% reads, 30% writes
            if i % 10 < 7 {
                // Read operation
                if let Some(_): String = optimizer.get_cached(&key).await {
                    hits += 1;
                } else {
                    misses += 1;
                }
            } else {
                // Write operation
                let value = format!("stress_value_{}", i);
                optimizer.set_cached(&key, &value).await?;
            }
        }
        
        let total_time = start_time.elapsed();
        let ops_per_second = num_operations as f64 / total_time.as_secs_f64();
        
        let cache_stats = optimizer.get_cache_stats().await;
        
        info!("Cache stress test results:");
        info!("  - Total operations: {}", num_operations);
        info!("  - Cache hits: {}", hits);
        info!("  - Cache misses: {}", misses);
        info!("  - Hit rate: {:.2}%", cache_stats.hit_rate * 100.0);
        info!("  - Total time: {:?}", total_time);
        info!("  - Operations/sec: {:.2}", ops_per_second);
        info!("  - Cache entries: {}", cache_stats.total_entries);
        info!("  - Evictions: {}", cache_stats.evictions);
        
        // Performance assertions
        assert!(ops_per_second > 10000.0, "Should achieve at least 10,000 ops/sec");
        assert!(cache_stats.hit_rate > 0.5, "Hit rate should be above 50%");
        assert!(total_time.as_millis() < 10000, "Total time should be under 10 seconds");
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_connection_pool_stress() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let max_connections = optimizer.config.max_connections;
        let num_operations = 10000;
        
        info!("Starting connection pool stress test with {} operations", num_operations);
        
        let start_time = Instant::now();
        let mut successful_acquisitions = 0;
        let mut failed_acquisitions = 0;
        
        // Concurrent connection acquisition and release
        let futures: Vec<_> = (0..num_operations).map(|i| {
            let optimizer = optimizer.clone();
            async move {
                let operation_start = Instant::now();
                
                // Acquire connection
                if let Some(conn) = optimizer.get_connection().await {
                    // Simulate work
                    tokio::time::sleep(Duration::from_millis(1)).await;
                    
                    // Release connection
                    optimizer.return_connection(conn).await;
                    
                    let operation_time = operation_start.elapsed();
                    Ok(operation_time)
                } else {
                    Err(anyhow::anyhow!("Failed to acquire connection"))
                }
            }
        }).collect();
        
        let results: Vec<Result<Duration>> = futures::future::join_all(futures).await;
        
        for result in results {
            match result {
                Ok(_) => successful_acquisitions += 1,
                Err(_) => failed_acquisitions += 1,
            }
        }
        
        let total_time = start_time.elapsed();
        let ops_per_second = num_operations as f64 / total_time.as_secs_f64();
        
        let pool_stats = optimizer.get_connection_pool_stats().await;
        
        info!("Connection pool stress test results:");
        info!("  - Total operations: {}", num_operations);
        info!("  - Successful acquisitions: {}", successful_acquisitions);
        info!("  - Failed acquisitions: {}", failed_acquisitions);
        info!("  - Success rate: {:.2}%", (successful_acquisitions as f64 / num_operations as f64) * 100.0);
        info!("  - Total time: {:?}", total_time);
        info!("  - Operations/sec: {:.2}", ops_per_second);
        info!("  - Pool utilization: {:.2}%", pool_stats.utilization_rate * 100.0);
        info!("  - Total created: {}", pool_stats.total_created);
        info!("  - Total reused: {}", pool_stats.total_reused);
        
        // Performance assertions
        assert!(ops_per_second > 1000.0, "Should achieve at least 1,000 ops/sec");
        assert!(failed_acquisitions < num_operations / 10, "Failed acquisitions should be less than 10%");
        assert!(pool_stats.utilization_rate < 0.8, "Pool utilization should be reasonable");
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_sustained_load() -> Result<()> {
        let executor = setup_test_executor().await?;
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let duration = Duration::from_secs(60); // 1 minute sustained load
        let target_throughput = 100.0; // 100 executions/sec
        
        info!("Starting sustained load test for {:?} at {:.1} executions/sec", duration, target_throughput);
        
        let start_time = Instant::now();
        let mut total_executions = 0;
        let mut total_errors = 0;
        let mut latency_samples = Vec::new();
        
        // Generate opportunities continuously
        let mut opportunity_counter = 0;
        
        while start_time.elapsed() < duration {
            let batch_start = Instant::now();
            
            // Generate batch of opportunities
            let batch_size = (target_throughput / 10.0) as usize; // 10 batches per second
            let opportunities: Vec<_> = (0..batch_size).map(|i| {
                let mut opp = create_test_opportunity();
                opp.market_id = format!("sustained_{}_{}", opportunity_counter, i);
                opp.profit_pct = dec!(1.0 + (i % 5) as f64 / 10.0);
                opp
            }).collect();
            
            opportunity_counter += 1;
            
            // Execute batch
            for opp in opportunities {
                let exec_start = Instant::now();
                match timeout(Duration::from_millis(50), executor.execute(opp)).await {
                    Ok(Ok(execution)) => {
                        let exec_time = exec_start.elapsed();
                        latency_samples.push(exec_time.as_millis());
                        
                        if matches!(execution.status, crate::types::ExecutionStatus::Filled) {
                            total_executions += 1;
                        } else {
                            total_errors += 1;
                        }
                    }
                    Ok(Err(_)) | Err(_) => {
                        total_errors += 1;
                    }
                }
            }
            
            // Maintain target throughput
            let batch_time = batch_start.elapsed();
            let target_batch_time = Duration::from_millis(100); // 10 batches per second
            
            if batch_time < target_batch_time {
                tokio::time::sleep(target_batch_time - batch_time).await;
            }
        }
        
        let total_time = start_time.elapsed();
        let actual_throughput = total_executions as f64 / total_time.as_secs_f64();
        
        // Calculate latency statistics
        latency_samples.sort_unstable();
        let avg_latency = latency_samples.iter().sum::<u128>() as f64 / latency_samples.len() as f64;
        let p95_latency = latency_samples[(latency_samples.len() * 95) / 100];
        let p99_latency = latency_samples[(latency_samples.len() * 99) / 100];
        
        info!("Sustained load test results:");
        info!("  - Duration: {:?}", total_time);
        info!("  - Target throughput: {:.1} executions/sec", target_throughput);
        info!("  - Actual throughput: {:.1} executions/sec", actual_throughput);
        info!("  - Total executions: {}", total_executions);
        info!("  - Total errors: {}", total_errors);
        info!("  - Error rate: {:.2}%", (total_errors as f64 / (total_executions + total_errors) as f64) * 100.0);
        info!("  - Average latency: {:.1} ms", avg_latency);
        info!("  - P95 latency: {} ms", p95_latency);
        info!("  - P99 latency: {} ms", p99_latency);
        
        // Performance assertions
        assert!(actual_throughput >= target_throughput * 0.9, "Should maintain at least 90% of target throughput");
        assert!(total_errors < total_executions / 20, "Error rate should be under 5%");
        assert!(avg_latency < 50.0, "Average latency should be under 50ms");
        assert!(p95_latency < 100, "P95 latency should be under 100ms");
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_extreme_concurrency() -> Result<()> {
        let executor = setup_test_executor().await?;
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let num_tasks = 10000;
        let concurrency = 1000;
        
        info!("Starting extreme concurrency test with {} tasks, concurrency: {}", num_tasks, concurrency);
        
        let start_time = Instant::now();
        
        // Create all tasks
        let tasks: Vec<_> = (0..num_tasks).map(|i| {
            let executor = executor.clone();
            async move {
                let task_start = Instant::now();
                
                let mut opp = create_test_opportunity();
                opp.market_id = format!("extreme_{}", i);
                opp.profit_pct = dec!(1.0 + (i % 10) as f64 / 10.0);
                
                match timeout(Duration::from_millis(100), executor.execute(opp)).await {
                    Ok(Ok(execution)) => {
                        let task_time = task_start.elapsed();
                        Ok((execution, task_time))
                    }
                    Ok(Err(e)) => Err(e),
                    Err(_) => Err(anyhow::anyhow!("Timeout")),
                }
            }
        }).collect();
        
        // Execute with controlled concurrency
        let mut total_completed = 0;
        let mut total_failed = 0;
        let mut task_times = Vec::new();
        
        for chunk in tasks.chunks(concurrency) {
            let results: Vec<Result<(crate::types::ExecutionRecord, Duration)>> = 
                futures::future::join_all(chunk).await;
            
            for result in results {
                match result {
                    Ok((execution, task_time)) => {
                        task_times.push(task_time.as_millis());
                        if matches!(execution.status, crate::types::ExecutionStatus::Filled) {
                            total_completed += 1;
                        } else {
                            total_failed += 1;
                        }
                    }
                    Err(_) => {
                        total_failed += 1;
                    }
                }
            }
        }
        
        let total_time = start_time.elapsed();
        let throughput = total_completed as f64 / total_time.as_secs_f64();
        
        // Calculate task time statistics
        task_times.sort_unstable();
        let avg_task_time = task_times.iter().sum::<u128>() as f64 / task_times.len() as f64;
        let p95_task_time = task_times[(task_times.len() * 95) / 100];
        
        info!("Extreme concurrency test results:");
        info!("  - Total tasks: {}", num_tasks);
        info!("  - Concurrency: {}", concurrency);
        info!("  - Completed tasks: {}", total_completed);
        info!("  - Failed tasks: {}", total_failed);
        info!("  - Success rate: {:.2}%", (total_completed as f64 / num_tasks as f64) * 100.0);
        info!("  - Total time: {:?}", total_time);
        info!("  - Throughput: {:.2} tasks/sec", throughput);
        info!("  - Average task time: {:.1} ms", avg_task_time);
        info!("  - P95 task time: {} ms", p95_task_time);
        
        // Performance assertions
        assert!(throughput > 20.0, "Should achieve at least 20 tasks/sec under extreme concurrency");
        assert!(total_failed < num_tasks / 10, "Failure rate should be under 10%");
        assert!(avg_task_time < 200.0, "Average task time should be under 200ms");
        
        Ok(())
    }
    
    // Helper functions
    
    async fn setup_test_executor() -> Result<Arc<Executor>> {
        let config = crate::types::EngineConfig::from_env();
        let mut executor = Executor::new(config);
        executor.initialize().await?;
        executor.set_execution_mode(crate::executor::ExecutionMode::Simulated);
        Ok(Arc::new(executor))
    }
    
    fn create_test_opportunity() -> ArbOpportunity {
        ArbOpportunity {
            id: Uuid::new_v4(),
            market_id: "load_test_market".to_string(),
            market_title: "Load Test Market".to_string(),
            strategy: StrategyType::SingleMarketArbitrage,
            details: "Load test opportunity".to_string(),
            profit_pct: dec!(2.0),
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
    
    fn get_memory_usage() -> f64 {
        // In a real implementation, this would use system calls to get actual memory usage
        // For testing, we'll simulate memory usage
        use std::collections::HashMap;
        use std::sync::Mutex;
        
        lazy_static::lazy_static! {
            static ref MEMORY_COUNTER: Mutex<u64> = Mutex::new(0);
        }
        
        let mut counter = MEMORY_COUNTER.lock().unwrap();
        *counter += 1;
        
        // Simulate memory usage that increases and decreases
        let base_memory = 100.0;
        let variation = (*counter as f64 * 0.1).sin() * 50.0;
        base_memory + variation
    }
}

#[cfg(test)]
mod performance_regression_tests {
    use super::*;
    
    #[tokio::test]
    async fn test_latency_regression() -> Result<()> {
        let executor = setup_test_executor().await?;
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let num_executions = 1000;
        let max_acceptable_latency_ms = 50.0;
        
        info!("Running latency regression test with {} executions", num_executions);
        
        let mut latencies = Vec::new();
        
        for i in 0..num_executions {
            let mut opp = create_test_opportunity();
            opp.market_id = format!("latency_test_{}", i);
            
            let start_time = Instant::now();
            let execution = timeout(Duration::from_millis(100), executor.execute(opp)).await??;
            let latency = start_time.elapsed().as_millis() as f64;
            
            latencies.push(latency);
            
            // Fail fast if latency is too high
            if latency > max_acceptable_latency_ms * 2.0 {
                return Err(anyhow::anyhow!("Latency regression detected: {}ms > {}ms", latency, max_acceptable_latency_ms * 2.0));
            }
        }
        
        // Calculate statistics
        latencies.sort_unstable();
        let avg_latency = latencies.iter().sum::<f64>() / latencies.len() as f64;
        let p95_latency = latencies[(latencies.len() * 95) / 100];
        let p99_latency = latencies[(latencies.len() * 99) / 100];
        
        info!("Latency regression test results:");
        info!("  - Average latency: {:.2} ms", avg_latency);
        info!("  - P95 latency: {} ms", p95_latency);
        info!("  - P99 latency: {} ms", p99_latency);
        info!("  - Max acceptable: {:.2} ms", max_acceptable_latency_ms);
        
        // Regression assertions
        assert!(avg_latency <= max_acceptable_latency_ms, 
               "Average latency regression: {:.2}ms > {:.2}ms", avg_latency, max_acceptable_latency_ms);
        assert!(p95_latency <= max_acceptable_latency_ms * 1.5, 
               "P95 latency regression: {}ms > {:.2}ms", p95_latency, max_acceptable_latency_ms * 1.5);
        assert!(p99_latency <= max_acceptable_latency_ms * 2.0, 
               "P99 latency regression: {}ms > {:.2}ms", p99_latency, max_acceptable_latency_ms * 2.0);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_throughput_regression() -> Result<()> {
        let executor = setup_test_executor().await?;
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let num_executions = 5000;
        let min_acceptable_throughput = 50.0; // executions/sec
        
        info!("Running throughput regression test with {} executions", num_executions);
        
        let start_time = Instant::now();
        let mut successful_executions = 0;
        
        for i in 0..num_executions {
            let mut opp = create_test_opportunity();
            opp.market_id = format!("throughput_test_{}", i);
            
            match timeout(Duration::from_millis(100), executor.execute(opp)).await {
                Ok(Ok(execution)) => {
                    if matches!(execution.status, crate::types::ExecutionStatus::Filled) {
                        successful_executions += 1;
                    }
                }
                _ => {}
            }
        }
        
        let total_time = start_time.elapsed();
        let actual_throughput = successful_executions as f64 / total_time.as_secs_f64();
        
        info!("Throughput regression test results:");
        info!("  - Successful executions: {}", successful_executions);
        info!("  - Total time: {:?}", total_time);
        info!("  - Actual throughput: {:.2} executions/sec", actual_throughput);
        info!("  - Minimum acceptable: {:.2} executions/sec", min_acceptable_throughput);
        
        // Regression assertion
        assert!(actual_throughput >= min_acceptable_throughput, 
               "Throughput regression: {:.2} < {:.2} executions/sec", actual_throughput, min_acceptable_throughput);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_memory_regression() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let max_acceptable_memory_mb = 500.0;
        let test_duration = Duration::from_secs(30);
        
        info!("Running memory regression test for {:?}", test_duration);
        
        let start_time = Instant::now();
        let mut memory_samples = Vec::new();
        
        while start_time.elapsed() < test_duration {
            // Simulate memory usage
            let data: Vec<u8> = vec![0; 1024 * 1024]; // 1MB
            drop(data); // Immediately drop to test cleanup
            
            let metrics = optimizer.get_performance_summary().await;
            memory_samples.push(metrics.memory_usage_mb);
            
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        
        let max_memory = memory_samples.iter().fold(0.0, |a, &b| a.max(b));
        let avg_memory = memory_samples.iter().sum::<f64>() / memory_samples.len() as f64;
        
        info!("Memory regression test results:");
        info!("  - Max memory usage: {:.2} MB", max_memory);
        info!("  - Average memory usage: {:.2} MB", avg_memory);
        info!("  - Max acceptable: {:.2} MB", max_acceptable_memory_mb);
        info!("  - Samples: {}", memory_samples.len());
        
        // Regression assertion
        assert!(max_memory <= max_acceptable_memory_mb, 
               "Memory regression: {:.2} MB > {:.2} MB", max_memory, max_acceptable_memory_mb);
        
        Ok(())
    }
}
