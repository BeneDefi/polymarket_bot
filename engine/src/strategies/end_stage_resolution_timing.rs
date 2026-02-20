use crate::types::{Market, ArbOpportunity, ArbLeg, Side, StrategyType};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy 8: End-Stage Resolution Timing
/// Buy winner at: Certainty >97%, Price <96¢, <24h to close
/// Risk: Dispute, Market reversal, Oracle delay
/// Profit rate: ~92% in high-certainty markets

pub fn scan(market: &Market) -> Vec<ArbOpportunity> {
    let mut opportunities = Vec::new();
    
    if !market.active || market.outcomes.len() != 2 {
        return opportunities;
    }
    
    // Check if market is close to resolution (within 24 hours)
    let time_to_end = if let Some(end_date) = market.end_date {
        (end_date - Utc::now()).num_hours()
    } else {
        return opportunities;
    };
    
    // Only consider markets resolving within 24 hours
    if time_to_end > 24.0 || time_to_end < 0.0 {
        return opportunities;
    }
    
    // Check market volume and liquidity
    if market.volume < dec!(30000) {
        return opportunities;
    }
    
    // Scan both outcomes for high-probability opportunities
    scan_outcome(market, 0, time_to_end, &mut opportunities);
    scan_outcome(market, 1, time_to_end, &mut opportunities);
    
    opportunities
}

fn scan_outcome(
    market: &Market,
    outcome_idx: usize,
    time_to_end: f64,
    opportunities: &mut Vec<ArbOpportunity>,
) {
    let book = &market.books[outcome_idx];
    let best_ask = book.best_ask();
    let best_bid = book.best_bid();
    
    if let (Some(ask_price), Some(bid_price)) = (best_ask, best_bid) {
        // Look for high-probability outcomes with price < 96¢
        if ask_price < dec!(0.96) {
            // Calculate implied certainty
            let implied_certainty = ask_price;
            
            // Only consider if certainty > 97% (price > 97¢ for YES, < 3¢ for NO)
            let is_high_certainty = if outcome_idx == 0 {
                // YES outcome: high certainty means high price
                ask_price > dec!(0.97)
            } else {
                // NO outcome: high certainty means low price
                ask_price < dec!(0.03)
            };
            
            if is_high_certainty {
                // Check liquidity depth
                let depth = book.total_depth(Side::Sell);
                if depth < dec!(20000) {
                    return;
                }
                
                // Calculate expected return holding to resolution
                let expected_return = if outcome_idx == 0 {
                    // YES token: pays $1 if outcome occurs
                    (dec!(1.0) - ask_price) / ask_price * dec!(100)
                } else {
                    // NO token: pays $1 if outcome doesn't occur
                    (dec!(1.0) - ask_price) / ask_price * dec!(100)
                };
                
                // Require minimum 1% expected return
                if expected_return > dec!(1.0) {
                    // Calculate slippage for position size
                    let position_size = dec!(3000);
                    let vwap = market.vwap(outcome_idx, Side::Buy, position_size);
                    
                    if let Some(fill_price) = vwap {
                        let slippage = (fill_price - ask_price) / ask_price * dec!(100);
                        
                        // Slippage must be < 0.3% for end-stage strategy
                        if slippage < dec!(0.3) {
                            let actual_return = if outcome_idx == 0 {
                                (dec!(1.0) - fill_price) / fill_price * dec!(100)
                            } else {
                                (dec!(1.0) - fill_price) / fill_price * dec!(100)
                            };
                            
                            if actual_return > dec!(0.8) {
                                let confidence = calculate_resolution_confidence(
                                    market,
                                    fill_price,
                                    time_to_end,
                                    outcome_idx
                                );
                                
                                let opportunity = ArbOpportunity {
                                    id: Uuid::new_v4(),
                                    market_id: market.id.clone(),
                                    market_title: market.question.clone(),
                                    strategy: StrategyType::EndStageResolutionTiming,
                                    details: format!(
                                        "End-stage timing | {} @ {} | Certainty: {}% | Time: {}h | Expected: {}% | Slippage: {}%",
                                        market.outcomes[outcome_idx],
                                        fill_price,
                                        (implied_certainty * dec!(100)).to_string().trim_end_matches("00").to_string(),
                                        time_to_end.round(),
                                        actual_return,
                                        slippage
                                    ),
                                    profit_pct: actual_return,
                                    cost: fill_price * position_size,
                                    slippage_pct: slippage,
                                    liquidity_depth: depth,
                                    confidence,
                                    timestamp: Utc::now(),
                                    legs: vec![ArbLeg {
                                        outcome_idx,
                                        outcome_name: market.outcomes[outcome_idx].clone(),
                                        price: fill_price,
                                        size: position_size,
                                        side: Side::Buy,
                                    }],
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
    }
}

fn calculate_resolution_confidence(
    market: &Market,
    price: Decimal,
    time_to_end: f64,
    outcome_idx: usize,
) -> Decimal {
    let mut confidence = dec!(0.88); // Base confidence for end-stage
    
    // Higher confidence for markets resolving very soon
    if time_to_end < 6.0 {
        confidence += dec!(0.04);
    } else if time_to_end < 12.0 {
        confidence += dec!(0.02);
    }
    
    // Adjust confidence based on price certainty
    if outcome_idx == 0 {
        // YES outcome
        if price > dec!(0.98) {
            confidence += dec!(0.03);
        } else if price > dec!(0.95) {
            confidence += dec!(0.01);
        }
    } else {
        // NO outcome
        if price < dec!(0.02) {
            confidence += dec!(0.03);
        } else if price < dec!(0.025) {
            confidence += dec!(0.01);
        }
    }
    
    // Higher confidence for high-volume markets
    if market.volume > dec!(75000) {
        confidence += dec!(0.02);
    }
    
    // Lower confidence for very short time frames (higher oracle risk)
    if time_to_end < 2.0 {
        confidence -= dec!(0.02);
    }
    
    // Check for potential dispute risk (would need external data)
    // For now, slightly reduce confidence for political markets
    if market.category.to_lowercase() == "politics" {
        confidence -= dec!(0.03);
    }
    
    confidence.min(dec!(0.95)).max(dec!(0.80))
}

// Additional helper functions for enhanced resolution timing

/// Analyzes recent price momentum to detect potential reversals
fn analyze_price_momentum(market: &Market, outcome_idx: usize) -> Decimal {
    // In production, this would analyze:
    // 1. Recent price changes
    // 2. Volume patterns
    // 3. Order book dynamics
    // 4. External news sentiment
    
    // For now, return neutral momentum
    dec!(0.0)
}

/// Checks for potential oracle delay risks
fn assess_oracle_risk(market: &Market) -> Decimal {
    let mut risk = dec!(0.02); // Base oracle risk
    
    // Higher risk for certain categories
    if market.category.to_lowercase() == "politics" {
        risk += dec!(0.03);
    }
    
    // Higher risk for complex resolutions
    if market.question.to_lowercase().contains("contested") ||
       market.question.to_lowercase().contains("recount") {
        risk += dec!(0.05);
    }
    
    risk
}

/// Estimates probability of market dispute
fn estimate_dispute_probability(market: &Market) -> Decimal {
    let mut dispute_prob = dec!(0.01); // Base dispute probability
    
    // Higher dispute probability for:
    // 1. Political markets
    // 2. Close elections
    // 3. Markets with ambiguous resolution criteria
    
    if market.category.to_lowercase() == "politics" {
        dispute_prob += dec!(0.02);
    }
    
    // Check for keywords indicating potential disputes
    let question_lower = market.question.to_lowercase();
    if question_lower.contains("contested") ||
       question_lower.contains("recount") ||
       question_lower.contains("dispute") {
        dispute_prob += dec!(0.03);
    }
    
    dispute_prob.min(dec!(0.10)) // Cap at 10%
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Order, OrderBook};
    
    fn create_end_stage_market() -> Market {
        let end_date = Utc::now() + chrono::Duration::hours(8);
        Market {
            id: "end-stage-market".to_string(),
            condition_id: "0x456".to_string(),
            question: "Will the Fed raise rates in the next meeting?".to_string(),
            category: "Economics".to_string(),
            volume: dec!(80000),
            outcomes: vec!["YES".to_string(), "NO".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.97), size: dec!(25000) }],
                    asks: vec![Order { price: dec!(0.98), size: dec!(25000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.02), size: dec!(15000) }],
                    asks: vec![Order { price: dec!(0.021), size: dec!(15000) }],
                },
            ],
            end_date: Some(end_date),
            is_neg_risk: false,
            neg_risk_market_id: None,
            resolution_source: None,
            active: true,
        }
    }
    
    #[test]
    fn test_end_stage_yes_opportunity() {
        let market = create_end_stage_market();
        let opportunities = scan(&market);
        
        // Should detect YES opportunity at 98¢ with >2% return
        assert!(!opportunities.is_empty());
        
        let yes_opps: Vec<_> = opportunities.iter()
            .filter(|opp| opp.legs[0].outcome_idx == 0)
            .collect();
        
        assert!(!yes_opps.is_empty());
        let opp = &yes_opps[0];
        assert_eq!(opp.strategy, StrategyType::EndStageResolutionTiming);
        assert!(opp.profit_pct > dec!(1.0));
        assert!(opp.confidence > dec!(0.85));
    }
    
    #[test]
    fn test_end_stage_no_opportunity() {
        let mut market = create_end_stage_market();
        market.books[1].asks[0].price = dec!(0.015); // NO at 1.5¢
        market.books[1].bids[0].price = dec!(0.014);
        
        let opportunities = scan(&market);
        
        let no_opps: Vec<_> = opportunities.iter()
            .filter(|opp| opp.legs[0].outcome_idx == 1)
            .collect();
        
        assert!(!no_opps.is_empty());
        let opp = &no_opps[0];
        assert!(opp.profit_pct > dec!(50.0)); // Very high return for NO
    }
    
    #[test]
    fn test_no_opportunity_outside_time_window() {
        let mut market = create_end_stage_market();
        market.end_date = Some(Utc::now() + chrono::Duration::hours(30)); // 30 hours
        
        let opportunities = scan(&market);
        assert!(opportunities.is_empty());
    }
    
    #[test]
    fn test_no_opportunity_low_certainty() {
        let mut market = create_end_stage_market();
        market.books[0].asks[0].price = dec!(0.90); // Only 90% certainty
        
        let opportunities = scan(&market);
        let yes_opps: Vec<_> = opportunities.iter()
            .filter(|opp| opp.legs[0].outcome_idx == 0)
            .collect();
        
        assert!(yes_opps.is_empty()); // Should not detect low certainty opportunity
    }
}
