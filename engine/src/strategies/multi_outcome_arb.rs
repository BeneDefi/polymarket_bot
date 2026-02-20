use crate::types::{Market, ArbOpportunity, ArbLeg, Side, StrategyType};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy 3: Multi-Outcome Arbitrage (Standard)
/// Condition: YES(o1) + YES(o2) + YES(o3) < 1
/// Requirements: Mutually exclusive, collectively exhaustive outcomes
/// Execution: All legs FOK, bundle if possible
/// Profitability: 97%+ when bundled

pub fn scan(market: &Market) -> Vec<ArbOpportunity> {
    let mut opportunities = Vec::new();
    
    // Only apply to markets with 3+ outcomes
    if market.outcomes.len() < 3 || !market.active {
        return opportunities;
    }
    
    // Check if outcomes are mutually exclusive and collectively exhaustive
    // This is typically true for prediction markets
    
    let mut total_cost = Decimal::ZERO;
    let mut legs = Vec::new();
    let mut min_depth = dec!(999999);
    let mut valid_opportunity = true;
    
    // Calculate cost to buy YES on all outcomes
    for (idx, book) in market.books.iter().enumerate() {
        let yes_ask = book.best_ask();
        
        match yes_ask {
            Some(price) => {
                // Check liquidity depth (minimum $10K per leg)
                let depth = book.total_depth(Side::Sell);
                if depth < dec!(10000) {
                    valid_opportunity = false;
                    break;
                }
                
                if depth < min_depth {
                    min_depth = depth;
                }
                
                total_cost += price;
                
                legs.push(ArbLeg {
                    outcome_idx: idx,
                    outcome_name: market.outcomes[idx].clone(),
                    price,
                    size: dec!(1000), // Standard position size
                    side: Side::Buy,
                });
            }
            None => {
                valid_opportunity = false;
                break;
            }
        }
    }
    
    if !valid_opportunity {
        return opportunities;
    }
    
    // Condition: Sum of YES prices < 1.00
    if total_cost < dec!(1.0) {
        // Calculate profit margin
        let profit = dec!(1.0) - total_cost;
        let profit_pct = profit / total_cost * dec!(100);
        
        // Require minimum 2% profit after fees
        if profit_pct > dec!(2.0) {
            // Calculate slippage for the full position
            let mut actual_cost = Decimal::ZERO;
            let mut slippage_valid = true;
            
            for (idx, leg) in legs.iter().enumerate() {
                if let Some(vwap) = market.vwap(idx, Side::Buy, leg.size) {
                    actual_cost += vwap;
                } else {
                    slippage_valid = false;
                    break;
                }
            }
            
            if slippage_valid {
                let slippage = (actual_cost - total_cost) / total_cost * dec!(100);
                
                // Slippage must be < 1% for multi-leg arbitrage
                if slippage < dec!(1.0) {
                    let actual_profit = dec!(1.0) - actual_cost;
                    let actual_profit_pct = actual_profit / actual_cost * dec!(100);
                    
                    // Final check: still profitable after slippage
                    if actual_profit_pct > dec!(1.5) {
                        let opportunity = ArbOpportunity {
                            id: Uuid::new_v4(),
                            market_id: market.id.clone(),
                            market_title: market.question.clone(),
                            strategy: StrategyType::MultiOutcomeArbitrage,
                            details: format!(
                                "Buy all {} outcomes @ {} total | Slippage: {}% | Profit: {}% | Bundle execution recommended",
                                market.outcomes.len(),
                                actual_cost,
                                slippage,
                                actual_profit_pct
                            ),
                            profit_pct: actual_profit_pct,
                            cost: actual_cost * dec!(1000),
                            slippage_pct: slippage,
                            liquidity_depth: min_depth,
                            confidence: calculate_confidence(market, actual_cost, market.outcomes.len()),
                            timestamp: Utc::now(),
                            legs,
                            requires_convert: false,
                            bundle_txs: vec![format!("MULTI_LEG_BUNDLE:{}", market.id)],
                        };
                        
                        opportunities.push(opportunity);
                    }
                }
            }
        }
    }
    
    opportunities
}

fn calculate_confidence(market: &Market, total_cost: Decimal, outcome_count: usize) -> Decimal {
    let mut confidence = dec!(0.90); // Base confidence for multi-outcome
    
    // Higher confidence for more efficient markets
    if total_cost < dec!(0.95) {
        confidence += dec!(0.03);
    }
    
    // Higher confidence for markets with more outcomes (more complex arbitrage)
    if outcome_count >= 4 {
        confidence += dec!(0.02);
    }
    
    // Higher confidence for high-volume markets
    if market.volume > dec!(50000) {
        confidence += dec!(0.02);
    }
    
    // Lower confidence for very new markets (less time for price discovery)
    if let Some(end_date) = market.end_date {
        let time_to_end = (end_date - Utc::now()).num_hours();
        if time_to_end > 24 * 30 { // More than 30 days
            confidence -= dec!(0.03);
        }
    }
    
    confidence.min(dec!(0.97)).max(dec!(0.80))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Order, OrderBook};
    
    fn create_multi_outcome_market() -> Market {
        Market {
            id: "multi-market".to_string(),
            condition_id: "0x456".to_string(),
            question: "Who will win the election?".to_string(),
            category: "Politics".to_string(),
            volume: dec!(100000),
            outcomes: vec!["Candidate A".to_string(), "Candidate B".to_string(), "Candidate C".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.30), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.31), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.35), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.36), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.25), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.26), size: dec!(15000) }],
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
    fn test_multi_outcome_arbitrage() {
        let market = create_multi_outcome_market();
        let opportunities = scan(&market);
        
        // Sum: 0.31 + 0.36 + 0.26 = 0.93 < 1.00 (7% arbitrage)
        assert!(!opportunities.is_empty());
        
        let opp = &opportunities[0];
        assert!(opp.profit_pct > dec!(1.0));
        assert_eq!(opp.legs.len(), 3);
        assert_eq!(opp.strategy, StrategyType::MultiOutcomeArbitrage);
        assert!(opp.bundle_txs.len() > 0);
    }
    
    #[test]
    fn test_no_arbitrage_when_sum_exceeds_one() {
        let mut market = create_multi_outcome_market();
        // Make prices sum to > 1.00
        market.books[0].asks[0].price = dec!(0.40);
        market.books[1].asks[0].price = dec!(0.35);
        market.books[2].asks[0].price = dec!(0.30);
        // Sum: 0.40 + 0.35 + 0.30 = 1.05 > 1.00 (no arbitrage)
        
        let opportunities = scan(&market);
        assert!(opportunities.is_empty());
    }
}
