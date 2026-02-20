use crate::types::{Market, ArbOpportunity, ArbLeg, Side, StrategyType, OrderType};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy 1: Single-Market Arbitrage
/// Condition: YES(o1) + NO(o2) < 1.00
/// Requirements: Combined price < 0.98 (after fees), liquidity > threshold, slippage < 0.5%
/// Execution: Fill-or-Kill or atomic execution
/// Capital: 1-3% per trade

pub fn scan(market: &Market) -> Vec<ArbOpportunity> {
    let mut opportunities = Vec::new();
    
    // Only apply to 2-outcome markets
    if market.outcomes.len() != 2 {
        return opportunities;
    }
    
    // Check if market is active and has sufficient liquidity
    if !market.active || market.volume < dec!(10000) {
        return opportunities;
    }
    
    // Get best ask prices for both outcomes
    let yes_ask = market.best_ask(0);
    let no_ask = market.best_ask(1);
    
    if let (Some(yes_price), Some(no_price)) = (yes_ask, no_ask) {
        let combined_cost = yes_price + no_price;
        
        // Condition: Combined cost < 0.98 (2% profit margin after fees)
        if combined_cost < dec!(0.98) {
            // Check liquidity depth (minimum $10K per leg)
            let yes_depth = market.books[0].total_depth(Side::Sell);
            let no_depth = market.books[1].total_depth(Side::Sell);
            
            if yes_depth >= dec!(10000) && no_depth >= dec!(10000) {
                // Calculate slippage for $1000 position size
                let position_size = dec!(1000);
                let yes_vwap = market.vwap(0, Side::Buy, position_size);
                let no_vwap = market.vwap(1, Side::Buy, position_size);
                
                if let (Some(yes_fill_price), Some(no_fill_price)) = (yes_vwap, no_vwap) {
                    let actual_cost = yes_fill_price + no_fill_price;
                    let slippage = (actual_cost - combined_cost) / combined_cost * dec!(100);
                    
                    // Slippage must be < 0.5%
                    if slippage < dec!(0.5) {
                        let profit_pct = (dec!(1) - actual_cost) / actual_cost * dec!(100);
                        
                        // Only proceed if profit > 1% after slippage
                        if profit_pct > dec!(1.0) {
                            let opportunity = ArbOpportunity {
                                id: Uuid::new_v4(),
                                market_id: market.id.clone(),
                                market_title: market.question.clone(),
                                strategy: StrategyType::SingleMarketArbitrage,
                                details: format!(
                                    "YES @ {} + NO @ {} = {} < 1.00 | Slippage: {}% | Profit: {}%",
                                    yes_price, no_price, actual_cost, slippage, profit_pct
                                ),
                                profit_pct,
                                cost: actual_cost * position_size,
                                slippage_pct: slippage,
                                liquidity_depth: yes_depth.min(no_depth),
                                confidence: calculate_confidence(market, actual_cost),
                                timestamp: Utc::now(),
                                legs: vec![
                                    ArbLeg {
                                        outcome_idx: 0,
                                        outcome_name: market.outcomes[0].clone(),
                                        price: yes_fill_price,
                                        size: position_size,
                                        side: Side::Buy,
                                    },
                                    ArbLeg {
                                        outcome_idx: 1,
                                        outcome_name: market.outcomes[1].clone(),
                                        price: no_fill_price,
                                        size: position_size,
                                        side: Side::Buy,
                                    },
                                ],
                                requires_convert: false,
                                bundle_txs: vec![],
                            };
                            
                            opportunities.push(opportunity);
                        }
                    }
                }
            }
        }
    }
    
    opportunities
}

fn calculate_confidence(market: &Market, combined_cost: Decimal) -> Decimal {
    let mut confidence = dec!(0.85); // Base confidence
    
    // Increase confidence based on market volume
    if market.volume > dec!(100000) {
        confidence += dec!(0.05);
    }
    
    // Increase confidence based on price efficiency
    if combined_cost < dec!(0.95) {
        confidence += dec!(0.05);
    }
    
    // Decrease confidence if market is volatile (check recent price changes)
    // This would require historical price data in a real implementation
    
    confidence.min(dec!(0.98)) // Cap at 98%
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Order, OrderBook};
    
    fn create_test_market() -> Market {
        Market {
            id: "test-market".to_string(),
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
            end_date: None,
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    #[test]
    fn test_single_market_arbitrage_detection() {
        let market = create_test_market();
        let opportunities = scan(&market);
        
        // Should detect arbitrage: 0.49 + 0.51 = 1.00 (no arbitrage)
        // Let's create a scenario with arbitrage
        let mut arb_market = market;
        arb_market.books[0].asks[0].price = dec!(0.47); // YES at 47¢
        arb_market.books[1].asks[0].price = dec!(0.48); // NO at 48¢
        // Combined: 0.95 < 1.00 (5% arbitrage)
        
        let opportunities = scan(&arb_market);
        assert!(!opportunities.is_empty());
        
        let opp = &opportunities[0];
        assert!(opp.profit_pct > dec!(1.0));
        assert_eq!(opp.legs.len(), 2);
        assert_eq!(opp.strategy, StrategyType::SingleMarketArbitrage);
    }
}
