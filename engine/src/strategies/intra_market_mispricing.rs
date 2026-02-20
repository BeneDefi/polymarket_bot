use crate::types::{Market, ArbOpportunity, ArbLeg, Side, StrategyType};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy 7: Intra-Market Mispricing Exploit
/// Detect: Sum(outcomes) ≠ 1, Deviation > 4%
/// Requirements: Atomic multi-leg execution, per-leg liquidity > $10K
/// Profitability: 97%+ when bundled

pub fn scan(market: &Market) -> Vec<ArbOpportunity> {
    let mut opportunities = Vec::new();
    
    // Only apply to markets with 3+ outcomes
    if market.outcomes.len() < 3 || !market.active {
        return opportunities;
    }
    
    // Calculate sum of best ask prices
    let mut total_sum = Decimal::ZERO;
    let mut legs = Vec::new();
    let mut min_depth = dec!(999999);
    let mut valid_opportunity = true;
    
    for (idx, book) in market.books.iter().enumerate() {
        let best_ask = book.best_ask();
        
        match best_ask {
            Some(price) => {
                total_sum += price;
                
                // Check liquidity depth
                let depth = book.total_depth(Side::Sell);
                if depth < dec!(10000) {
                    valid_opportunity = false;
                    break;
                }
                
                if depth < min_depth {
                    min_depth = depth;
                }
                
                legs.push(ArbLeg {
                    outcome_idx: idx,
                    outcome_name: market.outcomes[idx].clone(),
                    price,
                    size: dec!(1000),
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
    
    // Calculate deviation from perfect sum (1.00)
    let deviation = (total_sum - dec!(1.0)).abs() / dec!(1.0) * dec!(100);
    
    // Only consider deviations > 4%
    if deviation > dec!(4.0) {
        // Determine if sum is less than or greater than 1.00
        if total_sum < dec!(1.0) {
            // Sum < 1.00: Buy all outcomes (arbitrage opportunity)
            let profit = dec!(1.0) - total_sum;
            let profit_pct = profit / total_sum * dec!(100);
            
            // Require minimum 2% profit after fees
            if profit_pct > dec!(2.0) {
                // Calculate actual cost with slippage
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
                    let slippage = (actual_cost - total_sum) / total_sum * dec!(100);
                    
                    // Slippage must be < 1% for profitable execution
                    if slippage < dec!(1.0) {
                        let actual_profit = dec!(1.0) - actual_cost;
                        let actual_profit_pct = actual_profit / actual_cost * dec!(100);
                        
                        if actual_profit_pct > dec!(1.5) {
                            let opportunity = ArbOpportunity {
                                id: Uuid::new_v4(),
                                market_id: market.id.clone(),
                                market_title: market.question.clone(),
                                strategy: StrategyType::IntraMarketMispricing,
                                details: format!(
                                    "Mispricing: Sum {} < 1.00 | Deviation: {}% | Profit: {}% | Slippage: {}% | Atomic bundle required",
                                    actual_cost,
                                    deviation,
                                    actual_profit_pct,
                                    slippage
                                ),
                                profit_pct: actual_profit_pct,
                                cost: actual_cost * dec!(1000),
                                slippage_pct: slippage,
                                liquidity_depth: min_depth,
                                confidence: calculate_mispricing_confidence(market, total_sum, deviation),
                                timestamp: Utc::now(),
                                legs,
                                requires_convert: false,
                                bundle_txs: vec![format!("MISPRICING_BUNDLE:{}", market.id)],
                            };
                            
                            opportunities.push(opportunity);
                        }
                    }
                }
            }
        } else if total_sum > dec!(1.0) {
            // Sum > 1.00: Sell all outcomes (reverse arbitrage)
            // This would require short selling or having positions already
            // For now, we'll focus on buying opportunities
            
            // In a complete implementation, this would:
            // 1. Check if we have existing positions to sell
            // 2. Or implement short selling mechanisms
            // 3. Calculate profit from selling overpriced outcomes
        }
    }
    
    opportunities
}

fn calculate_mispricing_confidence(
    market: &Market,
    total_sum: Decimal,
    deviation: Decimal,
) -> Decimal {
    let mut confidence = dec!(0.85);
    
    // Higher confidence for larger deviations (clearer mispricing)
    if deviation > dec!(6.0) {
        confidence += dec!(0.05);
    } else if deviation > dec!(8.0) {
        confidence += dec!(0.08);
    }
    
    // Higher confidence for high-volume markets (more efficient pricing usually)
    if market.volume > dec!(100000) {
        confidence += dec!(0.03);
    }
    
    // Higher confidence for markets with more outcomes (more complex pricing)
    if market.outcomes.len() >= 4 {
        confidence += dec!(0.02);
    }
    
    // Adjust confidence based on how far from 1.00
    let distance_from_one = (total_sum - dec!(1.0)).abs();
    if distance_from_one > dec!(0.06) {
        confidence += dec!(0.03);
    }
    
    confidence.min(dec!(0.96)).max(dec!(0.80))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Order, OrderBook};
    
    fn create_mispriced_market() -> Market {
        Market {
            id: "mispriced-market".to_string(),
            condition_id: "0xdef".to_string(),
            question: "Who will win the World Cup?".to_string(),
            category: "Sports".to_string(),
            volume: dec!(150000),
            outcomes: vec![
                "Team A".to_string(),
                "Team B".to_string(), 
                "Team C".to_string(),
                "Team D".to_string(),
            ],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.20), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.21), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.25), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.26), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.18), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.19), size: dec!(15000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.15), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.16), size: dec!(15000) }],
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
    fn test_mispricing_detection() {
        let market = create_mispriced_market();
        let opportunities = scan(&market);
        
        // Sum: 0.21 + 0.26 + 0.19 + 0.16 = 0.82 < 1.00 (18% mispricing)
        assert!(!opportunities.is_empty());
        
        let opp = &opportunities[0];
        assert!(opp.profit_pct > dec!(10.0)); // Should be significant profit
        assert_eq!(opp.strategy, StrategyType::IntraMarketMispricing);
        assert_eq!(opp.legs.len(), 4);
        assert!(opp.bundle_txs.len() > 0);
        
        // Check that deviation is calculated correctly
        assert!(opp.details.contains("Deviation:"));
        assert!(opp.details.contains("%"));
    }
    
    #[test]
    fn test_no_mispricing_when_sum_close_to_one() {
        let mut market = create_mispriced_market();
        // Adjust prices to sum close to 1.00
        market.books[0].asks[0].price = dec!(0.25);
        market.books[1].asks[0].price = dec!(0.25);
        market.books[2].asks[0].price = dec!(0.25);
        market.books[3].asks[0].price = dec!(0.24);
        // Sum: 0.25 + 0.25 + 0.25 + 0.24 = 0.99 (1% deviation - below threshold)
        
        let opportunities = scan(&market);
        assert!(opportunities.is_empty());
    }
    
    #[test]
    fn test_insufficient_liquidity() {
        let mut market = create_mispriced_market();
        // Reduce liquidity below threshold
        for book in &mut market.books {
            for ask in &mut book.asks {
                ask.size = dec!(5000); // Below $10K threshold
            }
        }
        
        let opportunities = scan(&market);
        assert!(opportunities.is_empty());
    }
}
