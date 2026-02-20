use crate::types::{Market, ArbOpportunity, StrategyType, OrderBook, Order, Side, ExecutionRecord, ExecutionStatus};
use crate::strategies::*;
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
use anyhow::Result;

#[cfg(test)]
mod strategy_tests {
    use super::*;
    
    #[test]
    fn test_single_market_arbitrage_detection() -> Result<()> {
        let market = create_arbitrage_market();
        let opportunities = single_market_arb::scan(&market);
        
        assert!(!opportunities.is_empty(), "Should detect arbitrage opportunity");
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::SingleMarketArbitrage);
        assert!(opp.profit_pct > dec!(0));
        assert_eq!(opp.legs.len(), 2);
        
        // Verify arbitrage condition: YES + NO < 1.00
        let yes_price = opp.legs[0].price;
        let no_price = opp.legs[1].price;
        let combined_price = yes_price + no_price;
        assert!(combined_price < dec!(1.00), "Combined price should be less than 1.00");
        
        Ok(())
    }
    
    #[test]
    fn test_multi_outcome_arbitrage_detection() -> Result<()> {
        let market = create_multi_outcome_market();
        let opportunities = multi_outcome_arb::scan(&market);
        
        assert!(!opportunities.is_empty(), "Should detect multi-outcome arbitrage");
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::MultiOutcomeArbitrage);
        assert!(opp.profit_pct > dec!(0));
        assert!(opp.legs.len() >= 3);
        
        // Verify arbitrage condition: sum of YES prices < 1.00
        let combined_price: Decimal = opp.legs.iter().map(|leg| leg.price).sum();
        assert!(combined_price < dec!(1.00), "Combined price should be less than 1.00");
        
        Ok(())
    }
    
    #[test]
    fn test_neg_risk_convert_detection() -> Result<()> {
        let market = create_neg_risk_market();
        let opportunities = neg_risk_convert::scan(&market);
        
        assert!(!opportunities.is_empty(), "Should detect NegRisk CONVERT opportunity");
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::NegRiskConvert);
        assert!(opp.profit_pct > dec!(0));
        assert!(opp.requires_convert);
        
        // Verify NegRisk condition
        assert!(market.is_neg_risk, "Market should be NegRisk");
        assert!(opp.legs.len() >= 3, "Should have at least 3 outcomes");
        
        Ok(())
    }
    
    #[test]
    fn test_high_probability_bond_detection() -> Result<()> {
        let market = create_high_probability_market();
        let opportunities = high_probability_bond::scan(&market);
        
        assert!(!opportunities.is_empty(), "Should detect high probability bond");
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::HighProbabilityBond);
        assert!(opp.profit_pct > dec!(0));
        
        // Verify bond condition: high probability outcome
        let price = opp.legs[0].price;
        assert!(price >= dec!(0.95) || price <= dec!(0.05), 
               "Price should be >=95¢ or <=5¢");
        
        Ok(())
    }
    
    #[test]
    fn test_latency_sniping_detection() -> Result<()> {
        let market = create_market_with_large_order();
        let pending_txs = vec![create_large_pending_transaction()];
        let opportunities = latency_sniping::scan(&market, &pending_txs);
        
        assert!(!opportunities.is_empty(), "Should detect latency sniping opportunity");
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::LatencySniping);
        assert!(opp.profit_pct > dec!(0));
        
        // Verify sniping condition
        assert!(!pending_txs.is_empty(), "Should have pending transactions");
        
        Ok(())
    }
    
    #[test]
    fn test_intra_market_mispricing_detection() -> Result<()> {
        let market = create_mispriced_market();
        let opportunities = intra_market_mispricing::scan(&market);
        
        assert!(!opportunities.is_empty(), "Should detect intra-market mispricing");
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::IntraMarketMispricing);
        assert!(opp.profit_pct > dec!(0));
        
        // Verify mispricing condition: sum ≠ 1, deviation > 4%
        let combined_price: Decimal = opp.legs.iter().map(|leg| leg.price).sum();
        let deviation = (combined_price - dec!(1.00)).abs();
        assert!(deviation > dec!(0.04), "Deviation should be > 4%");
        
        Ok(())
    }
    
    #[test]
    fn test_end_stage_resolution_timing_detection() -> Result<()> {
        let market = create_end_stage_market();
        let opportunities = end_stage_resolution_timing::scan(&market);
        
        assert!(!opportunities.is_empty(), "Should detect end-stage resolution timing");
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::EndStageResolutionTiming);
        assert!(opp.profit_pct > dec!(0));
        
        // Verify end-stage condition
        if let Some(end_date) = market.end_date {
            let time_to_close = end_date - Utc::now();
            assert!(time_to_close.num_hours() < 24, "Should be <24h to close");
        }
        
        Ok(())
    }
    
    #[test]
    fn test_bundle_atomic_detection() -> Result<()> {
        let market = create_multi_leg_market();
        let opportunities = bundle_atomic::scan(&market);
        
        assert!(!opportunities.is_empty(), "Should detect bundle atomic opportunity");
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::BundleAtomic);
        assert!(opp.profit_pct > dec!(0));
        assert!(opp.legs.len() > 2, "Should have multiple legs");
        
        Ok(())
    }
    
    // Helper functions for strategy tests
    
    fn create_arbitrage_market() -> Market {
        Market {
            id: "arb_market".to_string(),
            condition_id: "0x123".to_string(),
            question: "Test Market".to_string(),
            category: "Test".to_string(),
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
    
    fn create_multi_outcome_market() -> Market {
        Market {
            id: "multi_market".to_string(),
            condition_id: "0x456".to_string(),
            question: "Multi Outcome Market".to_string(),
            category: "Test".to_string(),
            volume: dec!(75000),
            outcomes: vec!["A".to_string(), "B".to_string(), "C".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.30), size: dec!(10000) }],
                    asks: vec![Order { price: dec!(0.31), size: dec!(10000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.25), size: dec!(10000) }],
                    asks: vec![Order { price: dec!(0.26), size: dec!(10000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.35), size: dec!(10000) }],
                    asks: vec![Order { price: dec!(0.36), size: dec!(10000) }],
                },
            ],
            end_date: Some(Utc::now() + chrono::Duration::hours(48)),
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    fn create_neg_risk_market() -> Market {
        Market {
            id: "negrisk_market".to_string(),
            condition_id: "0x789".to_string(),
            question: "NegRisk Market".to_string(),
            category: "NegRisk".to_string(),
            volume: dec!(100000),
            outcomes: vec!["A".to_string(), "B".to_string(), "C".to_string(), "D".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.20), size: dec!(20000) }],
                    asks: vec![Order { price: dec!(0.21), size: dec!(20000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.22), size: dec!(20000) }],
                    asks: vec![Order { price: dec!(0.23), size: dec!(20000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.24), size: dec!(20000) }],
                    asks: vec![Order { price: dec!(0.25), size: dec!(20000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.26), size: dec!(20000) }],
                    asks: vec![Order { price: dec!(0.27), size: dec!(20000) }],
                },
            ],
            end_date: Some(Utc::now() + chrono::Duration::hours(72)),
            is_neg_risk: true,
            neg_risk_market_id: Some("0xABC".to_string()),
            resolution_source: None,
            active: true,
        }
    }
    
    fn create_high_probability_market() -> Market {
        Market {
            id: "bond_market".to_string(),
            condition_id: "0xDEF".to_string(),
            question: "High Probability Market".to_string(),
            category: "Bond".to_string(),
            volume: dec!(25000),
            outcomes: vec!["YES".to_string(), "NO".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.96), size: dec!(8000) }],
                    asks: vec![Order { price: dec!(0.97), size: dec!(8000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.03), size: dec!(2000) }],
                    asks: vec![Order { price: dec!(0.04), size: dec!(2000) }],
                },
            ],
            end_date: Some(Utc::now() + chrono::Duration::hours(12)),
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    fn create_market_with_large_order() -> Market {
        Market {
            id: "large_order_market".to_string(),
            condition_id: "0x111".to_string(),
            question: "Large Order Market".to_string(),
            category: "Test".to_string(),
            volume: dec!(100000),
            outcomes: vec!["YES".to_string(), "NO".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![
                        Order { price: dec!(0.45), size: dec!(5000) },
                        Order { price: dec!(0.44), size: dec!(10000) },
                    ],
                    asks: vec![
                        Order { price: dec!(0.46), size: dec!(5000) },
                        Order { price: dec!(0.47), size: dec!(10000) },
                    ],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.54), size: dec!(5000) }],
                    asks: vec![Order { price: dec!(0.55), size: dec!(5000) }],
                },
            ],
            end_date: Some(Utc::now() + chrono::Duration::hours(6)),
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    fn create_mispriced_market() -> Market {
        Market {
            id: "mispriced_market".to_string(),
            condition_id: "0x222".to_string(),
            question: "Mispriced Market".to_string(),
            category: "Test".to_string(),
            volume: dec!(60000),
            outcomes: vec!["A".to_string(), "B".to_string(), "C".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.35), size: dec!(10000) }],
                    asks: vec![Order { price: dec!(0.36), size: dec!(10000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.40), size: dec!(10000) }],
                    asks: vec![Order { price: dec!(0.41), size: dec!(10000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.30), size: dec!(10000) }],
                    asks: vec![Order { price: dec!(0.31), size: dec!(10000) }],
                },
            ],
            end_date: Some(Utc::now() + chrono::Duration::hours(36)),
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    fn create_end_stage_market() -> Market {
        Market {
            id: "end_stage_market".to_string(),
            condition_id: "0x333".to_string(),
            question: "End Stage Market".to_string(),
            category: "Timing".to_string(),
            volume: dec!(80000),
            outcomes: vec!["YES".to_string(), "NO".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.94), size: dec!(12000) }],
                    asks: vec![Order { price: dec!(0.95), size: dec!(12000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.06), size: dec!(8000) }],
                    asks: vec![Order { price: dec!(0.07), size: dec!(8000) }],
                },
            ],
            end_date: Some(Utc::now() + chrono::Duration::hours(18)),
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    fn create_multi_leg_market() -> Market {
        Market {
            id: "multi_leg_market".to_string(),
            condition_id: "0x444".to_string(),
            question: "Multi Leg Market".to_string(),
            category: "Bundle".to_string(),
            volume: dec!(120000),
            outcomes: vec!["A".to_string(), "B".to_string(), "C".to_string(), "D".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.22), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.23), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.28), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.29), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.25), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.26), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.20), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.21), size: dec!(15000) }],
                },
            ],
            end_date: Some(Utc::now() + chrono::Duration::hours(48)),
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    fn create_large_pending_transaction() -> crate::types::PendingTx {
        crate::types::PendingTx {
            tx_hash: "0x1234567890abcdef".to_string(),
            from: "0xabcdef1234567890".to_string(),
            to: "0x567890abcdef1234".to_string(),
            value_usd: dec!(50000),
            method: "buyShares".to_string(),
            market_id: Some("large_order_market".to_string()),
            detected_at: Utc::now(),
        }
    }
}

#[cfg(test)]
mod risk_tests {
    use super::*;
    
    #[test]
    fn test_risk_validation_profit_threshold() -> Result<()> {
        let risk_engine = RiskEngine::new();
        let market = create_arbitrage_market();
        
        // Create opportunity with low profit
        let mut opp = create_test_opportunity();
        opp.profit_pct = dec!(0.5); // Below default threshold of 1%
        
        let result = risk_engine.validate_opportunity(&opp, &market);
        assert!(result.is_err(), "Should reject low profit opportunity");
        
        // Create opportunity with acceptable profit
        opp.profit_pct = dec!(2.0);
        let result = risk_engine.validate_opportunity(&opp, &market);
        assert!(result.is_ok(), "Should accept acceptable profit opportunity");
        
        Ok(())
    }
    
    #[test]
    fn test_risk_validation_exposure_limits() -> Result<()> {
        let risk_engine = RiskEngine::new();
        let market = create_arbitrage_market();
        
        // Create opportunity with high cost
        let mut opp = create_test_opportunity();
        opp.cost = dec!(100000); // Above default max exposure
        
        let result = risk_engine.validate_opportunity(&opp, &market);
        assert!(result.is_err(), "Should reject high exposure opportunity");
        
        // Create opportunity with acceptable cost
        opp.cost = dec!(1000);
        let result = risk_engine.validate_opportunity(&opp, &market);
        assert!(result.is_ok(), "Should accept acceptable exposure opportunity");
        
        Ok(())
    }
    
    #[test]
    fn test_risk_validation_slippage() -> Result<()> {
        let risk_engine = RiskEngine::new();
        let market = create_arbitrage_market();
        
        // Create opportunity with high slippage
        let mut opp = create_test_opportunity();
        opp.slippage_pct = dec!(1.0); // Above default max slippage
        
        let result = risk_engine.validate_opportunity(&opp, &market);
        assert!(result.is_err(), "Should reject high slippage opportunity");
        
        // Create opportunity with acceptable slippage
        opp.slippage_pct = dec!(0.2);
        let result = risk_engine.validate_opportunity(&opp, &market);
        assert!(result.is_ok(), "Should accept acceptable slippage opportunity");
        
        Ok(())
    }
    
    #[test]
    fn test_strategy_specific_limits() -> Result<()> {
        let mut risk_engine = RiskEngine::new();
        
        // Set strategy-specific limits
        risk_engine.strategy_exposure_limits.insert(
            StrategyType::LatencySniping, 
            dec!(0.02) // 2% max for latency sniping
        );
        
        let market = create_arbitrage_market();
        
        // Create latency sniping opportunity with high exposure
        let mut opp = create_test_opportunity();
        opp.strategy = StrategyType::LatencySniping;
        opp.cost = dec!(5000); // 5% of assumed $100K capital
        
        let result = risk_engine.validate_opportunity(&opp, &market);
        assert!(result.is_err(), "Should reject high exposure latency sniping");
        
        // Create acceptable latency sniping opportunity
        opp.cost = dec!(1500); // 1.5% of capital
        let result = risk_engine.validate_opportunity(&opp, &market);
        assert!(result.is_ok(), "Should accept acceptable latency sniping");
        
        Ok(())
    }
    
    fn create_test_opportunity() -> ArbOpportunity {
        ArbOpportunity {
            id: Uuid::new_v4(),
            market_id: "test_market".to_string(),
            market_title: "Test Market".to_string(),
            strategy: StrategyType::SingleMarketArbitrage,
            details: "Test opportunity".to_string(),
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
    
    fn create_arbitrage_market() -> Market {
        Market {
            id: "test_market".to_string(),
            condition_id: "0x123".to_string(),
            question: "Test Market".to_string(),
            category: "Test".to_string(),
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
}

#[cfg(test)]
mod security_tests {
    use super::*;
    
    #[tokio::test]
    async fn test_authentication_service() -> Result<()> {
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
        
        // Test rate limiting
        for _ in 0..600 {
            let result = auth_service.authenticate_request(&api_key, "127.0.0.1", "test").await;
            if result.is_err() {
                assert!(result.unwrap_err().to_string().contains("Rate limit exceeded"));
                break;
            }
        }
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_encryption_service() -> Result<()> {
        let encryption_service = EncryptionService::new(crate::security::encryption::EncryptionConfig::default())?;
        
        let sensitive_data = b"test_sensitive_data";
        
        // Test encryption/decryption
        let encrypted = encryption_service.encrypt_data(sensitive_data, None).await?;
        let decrypted = encryption_service.decrypt_data(&encrypted).await?;
        assert_eq!(sensitive_data.to_vec(), decrypted);
        
        // Test private key encryption
        let password = "test_password_123";
        let encrypted_private_key = encryption_service.encrypt_private_key(sensitive_data, password).await?;
        let decrypted_private_key = encryption_service.decrypt_private_key(&encrypted_private_key, password).await?;
        assert_eq!(sensitive_data.to_vec(), decrypted_private_key);
        
        // Test digital signatures
        let message = b"test_message";
        let (private_key, public_key) = encryption_service.generate_ed25519_keypair()?;
        let signature = encryption_service.sign_message(message, &private_key)?;
        let is_valid = encryption_service.verify_signature(message, &signature)?;
        assert!(is_valid);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_audit_service() -> Result<()> {
        let audit_service = AuditService::new(
            crate::security::audit::AuditConfig::default(),
            crate::security::audit::RetentionPolicy::default(),
        );
        
        // Test authentication logging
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
        ).await?;
        
        // Test trade execution logging
        audit_service.log_trade_execution(
            "user123",
            "session456",
            StrategyType::SingleMarketArbitrage,
            "market_789",
            2.5,
            1000.0,
            45,
            Some(150000),
            Some("0x123".to_string()),
            true,
            None,
        ).await?;
        
        // Test risk violation logging
        audit_service.log_risk_violation(
            "user123",
            "session456",
            "exposure_limit",
            "position_size",
            5.0,
            3.0,
            Some(StrategyType::LatencySniping),
            true,
        ).await?;
        
        // Query audit log
        let filters = crate::security::audit::AuditFilters {
            event_type: Some(crate::security::audit::AuditEventType::Authentication),
            ..Default::default()
        };
        
        let entries = audit_service.query_audit_log(filters, Some(10)).await?;
        assert!(!entries.is_empty());
        
        // Generate compliance report
        let report = audit_service.generate_compliance_report(
            Utc::now() - chrono::Duration::hours(1),
            Utc::now(),
        ).await?;
        
        assert!(report.total_events > 0);
        assert!(report.authentication_events > 0);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_firewall_service() -> Result<()> {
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
        
        // Test IP blocking
        let ip_to_block: std::net::IpAddr = "192.168.1.100".parse()?;
        firewall_service.block_ip(ip_to_block, 24, "Test block").await?;
        
        let mut blocked_context = context;
        blocked_context.ip = ip_to_block;
        
        let result = firewall_service.evaluate_request(&blocked_context).await?;
        assert_eq!(result.action, crate::security::firewall::FirewallAction::Deny);
        
        Ok(())
    }
}

#[cfg(test)]
mod performance_tests {
    use super::*;
    
    #[tokio::test]
    async fn test_latency_tracking() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        // Measure operation latency
        let result = optimizer.measure_operation(
            || {
                std::thread::sleep(std::time::Duration::from_millis(50));
                42
            },
            "test_operation",
            "test_component",
        ).await;
        
        assert_eq!(result, 42);
        
        // Check latency metrics
        let latency_summary = optimizer.get_latency_summary().await;
        assert!(latency_summary.contains_key("p95"));
        assert!(latency_summary.contains_key("p99"));
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_caching() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        // Test cache set/get
        let test_data = "cached_test_data";
        optimizer.set_cached("test_key", &test_data).await?;
        
        let cached_data: Option<String> = optimizer.get_cached("test_key").await;
        assert_eq!(cached_data, Some(test_data.to_string()));
        
        // Test cache miss
        let miss_data: Option<String> = optimizer.get_cached("nonexistent_key").await;
        assert!(miss_data.is_none());
        
        // Check cache stats
        let cache_stats = optimizer.get_cache_stats().await;
        assert_eq!(cache_stats.total_entries, 1);
        assert_eq!(cache_stats.hits, 1);
        assert_eq!(cache_stats.misses, 1);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_parallel_execution() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let tasks = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
        let results = optimizer.parallel_execute(tasks, |x| x * 2).await;
        
        assert_eq!(results, vec![2, 4, 6, 8, 10, 12, 14, 16, 18, 20]);
        
        // Check performance metrics
        let metrics = optimizer.get_performance_summary().await;
        assert!(metrics.total_requests > 0);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_batch_processing() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        let items = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let results = optimizer.batch_process(items, |batch| {
            batch.iter().map(|x| x * 3).collect()
        }).await;
        
        assert_eq!(results, vec![3, 6, 9, 12, 15, 18, 21, 24, 27, 30, 33, 36]);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_connection_pool() -> Result<()> {
        let optimizer = PerformanceOptimizer::new(crate::performance::PerformanceConfig::default());
        optimizer.start_monitoring().await?;
        
        // Test connection acquisition and release
        let connection = optimizer.get_connection().await;
        assert!(connection.is_some());
        
        let conn = connection.unwrap();
        optimizer.return_connection(conn).await;
        
        // Check connection pool stats
        let pool_stats = optimizer.get_connection_pool_stats().await;
        assert_eq!(pool_stats.total_connections, 1);
        assert_eq!(pool_stats.active_connections, 0);
        
        Ok(())
    }
}

#[cfg(test)]
mod error_handling_tests {
    use super::*;
    
    #[tokio::test]
    async fn test_error_classification() -> Result<()> {
        let error_service = ErrorHandlingService::new(crate::error_handling::ErrorHandlingConfig::default());
        
        // Test network error classification
        let network_error = crate::error_handling::EngineError::Network("Connection refused".to_string());
        let classification = error_service.classify_error(&network_error).await;
        
        assert_eq!(classification.error_type, "NETWORK_CONNECTION");
        assert_eq!(classification.severity, crate::error_handling::ErrorSeverity::High);
        assert!(classification.auto_recovery);
        
        // Test validation error classification
        let validation_error = crate::error_handling::EngineError::Validation("Invalid parameter".to_string());
        let classification = error_service.classify_error(&validation_error).await;
        
        assert_eq!(classification.error_type, "VALIDATION");
        assert_eq!(classification.severity, crate::error_handling::ErrorSeverity::Low);
        assert!(!classification.auto_recovery);
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_circuit_breaker() -> Result<()> {
        let error_service = ErrorHandlingService::new(crate::error_handling::ErrorHandlingConfig::default());
        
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
        
        Ok(())
    }
    
    #[tokio::test]
    async fn test_error_recovery() -> Result<()> {
        let error_service = ErrorHandlingService::new(crate::error_handling::ErrorHandlingConfig::default());
        
        let retryable_error = crate::error_handling::EngineError::Network("Temporary failure".to_string());
        let context = std::collections::HashMap::new();
        
        let result = error_service.handle_error(&retryable_error, "test_component", context).await;
        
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
        
        // Check error metrics
        let metrics = error_service.get_error_metrics().await;
        assert!(metrics.total_errors > 0);
        
        Ok(())
    }
}
