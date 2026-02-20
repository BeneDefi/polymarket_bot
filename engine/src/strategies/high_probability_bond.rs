use crate::types::{Market, ArbOpportunity, ArbLeg, Side, StrategyType};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy 5: High-Probability "Bond" Strategy
/// Buy: YES at 95-99¢ OR NO at <3-5¢ for absurd outcomes
/// Acts like short-duration yield with high certainty
/// Conditions: Certainty >97%, no pending dispute, resolution <24h (ideal)
/// Risk: Black swan, Oracle delay, settlement dispute
/// Capital allocation: Max 4% per event, diversified across categories

pub fn scan(market: &Market) -> Vec<ArbOpportunity> {
    let mut opportunities = Vec::new();
    
    if !market.active || market.outcomes.len() != 2 {
        return opportunities;
    }
    
    // Check if market is close to resolution (within 24-48 hours)
    let time_to_end = if let Some(end_date) = market.end_date {
        (end_date - Utc::now()).num_hours()
    } else {
        return opportunities; // Skip markets without clear end date
    };
    
    // Prefer markets resolving within 24 hours, up to 48 hours acceptable
    if time_to_end > 48.0 || time_to_end < 0.0 {
        return opportunities;
    }
    
    // Check market volume and liquidity
    if market.volume < dec!(20000) {
        return opportunities;
    }
    
    // Strategy 5A: High-probability YES bonds (95-99¢)
    scan_yes_bonds(market, &mut opportunities, time_to_end);
    
    // Strategy 5B: Low-probability NO bonds (<5¢ for absurd outcomes)
    scan_no_bonds(market, &mut opportunities, time_to_end);
    
    opportunities
}

fn scan_yes_bonds(market: &Market, opportunities: &mut Vec<ArbOpportunity>, time_to_end: f64) {
    let yes_ask = market.best_ask(0);
    let yes_bid = market.best_bid(0);
    
    if let (Some(ask_price), Some(bid_price)) = (yes_ask, yes_bid) {
        // YES in the 95-99¢ range
        if ask_price >= dec!(0.95) && ask_price <= dec!(0.99) {
            // Check liquidity depth
            let yes_depth = market.books[0].total_depth(Side::Sell);
            if yes_depth < dec!(15000) {
                return;
            }
            
            // Calculate implied probability (should be >97%)
            let implied_prob = ask_price;
            if implied_prob < dec!(0.97) {
                return;
            }
            
            // Calculate expected return holding to resolution
            let expected_return = (dec!(1.0) - ask_price) / ask_price * dec!(100);
            
            // Only proceed if expected return > 1% (yield)
            if expected_return > dec!(1.0) {
                // Calculate slippage for position size
                let position_size = dec!(2000);
                let vwap = market.vwap(0, Side::Buy, position_size);
                
                if let Some(fill_price) = vwap {
                    let slippage = (fill_price - ask_price) / ask_price * dec!(100);
                    
                    // Slippage must be minimal (<0.2% for bond strategy)
                    if slippage < dec!(0.2) {
                        let actual_return = (dec!(1.0) - fill_price) / fill_price * dec!(100);
                        
                        if actual_return > dec!(0.8) { // Still >0.8% after slippage
                            let confidence = calculate_bond_confidence(
                                market, 
                                fill_price, 
                                time_to_end, 
                                true // YES bond
                            );
                            
                            let opportunity = ArbOpportunity {
                                id: Uuid::new_v4(),
                                market_id: market.id.clone(),
                                market_title: market.question.clone(),
                                strategy: StrategyType::HighProbabilityBond,
                                details: format!(
                                    "YES bond @ {} | Implied prob: {}% | Time to end: {}h | Expected yield: {}% | Slippage: {}%",
                                    fill_price,
                                    (fill_price * dec!(100)).to_string().trim_end_matches("00").to_string(),
                                    time_to_end.round(),
                                    actual_return,
                                    slippage
                                ),
                                profit_pct: actual_return,
                                cost: fill_price * position_size,
                                slippage_pct: slippage,
                                liquidity_depth: yes_depth,
                                confidence,
                                timestamp: Utc::now(),
                                legs: vec![ArbLeg {
                                    outcome_idx: 0,
                                    outcome_name: market.outcomes[0].clone(),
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

fn scan_no_bonds(market: &Market, opportunities: &mut Vec<ArbOpportunity>, time_to_end: f64) {
    let no_ask = market.best_ask(1);
    let no_bid = market.best_bid(1);
    
    if let (Some(ask_price), Some(bid_price)) = (no_ask, no_bid) {
        // NO at <5¢ for absurd outcomes
        if ask_price < dec!(0.05) {
            // Check liquidity depth
            let no_depth = market.books[1].total_depth(Side::Sell);
            if no_depth < dec!(10000) {
                return;
            }
            
            // For NO bonds, we need to assess if this is truly an "absurd" outcome
            // This would require sentiment analysis or external data in production
            let is_absurd = assess_absurdity(market);
            
            if is_absurd {
                // Calculate expected return (NO pays $1 if outcome doesn't occur)
                let expected_return = (dec!(1.0) - ask_price) / ask_price * dec!(100);
                
                // Require much higher return for NO bonds due to tail risk
                if expected_return > dec!(10.0) { // >1000% return
                    // Calculate slippage
                    let position_size = dec!(1000); // Smaller position for NO bonds
                    let vwap = market.vwap(1, Side::Buy, position_size);
                    
                    if let Some(fill_price) = vwap {
                        let slippage = (fill_price - ask_price) / ask_price * dec!(100);
                        
                        if slippage < dec!(0.5) { // Higher slippage tolerance for NO bonds
                            let actual_return = (dec!(1.0) - fill_price) / fill_price * dec!(100);
                            
                            if actual_return > dec!(8.0) { // Still >800% after slippage
                                let confidence = calculate_bond_confidence(
                                    market,
                                    fill_price,
                                    time_to_end,
                                    false // NO bond
                                );
                                
                                let opportunity = ArbOpportunity {
                                    id: Uuid::new_v4(),
                                    market_id: market.id.clone(),
                                    market_title: market.question.clone(),
                                    strategy: StrategyType::HighProbabilityBond,
                                    details: format!(
                                        "NO bond @ {} | Absurd outcome | Time to end: {}h | Expected yield: {}% | Slippage: {}%",
                                        fill_price,
                                        time_to_end.round(),
                                        actual_return,
                                        slippage
                                    ),
                                    profit_pct: actual_return,
                                    cost: fill_price * position_size,
                                    slippage_pct: slippage,
                                    liquidity_depth: no_depth,
                                    confidence,
                                    timestamp: Utc::now(),
                                    legs: vec![ArbLeg {
                                        outcome_idx: 1,
                                        outcome_name: market.outcomes[1].clone(),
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

fn assess_absurdity(market: &Market) -> bool {
    // In production, this would use:
    // - Sentiment analysis
    // - Expert predictions
    // - Historical data
    // - External news sources
    
    // For now, use heuristics based on market question and category
    let question_lower = market.question.to_lowercase();
    
    // Examples of potentially absurd outcomes
    let absurd_keywords = vec![
        "alien invasion",
        "zombie apocalypse", 
        "time travel",
        "teleportation",
        "immortality discovered",
        "moon base built",
        "mars colony established"
    ];
    
    for keyword in absurd_keywords {
        if question_lower.contains(keyword) {
            return true;
        }
    }
    
    // Also consider certain categories as higher risk
    if market.category.to_lowercase() == "entertainment" || 
       market.category.to_lowercase() == "conspiracy" {
        return true;
    }
    
    false
}

fn calculate_bond_confidence(market: &Market, price: Decimal, time_to_end: f64, is_yes_bond: bool) -> Decimal {
    let mut confidence = dec!(0.85);
    
    if is_yes_bond {
        // Higher confidence for YES bonds with higher prices
        if price > dec!(0.97) {
            confidence += dec!(0.05);
        }
        
        // Higher confidence for markets resolving soon
        if time_to_end < 12.0 {
            confidence += dec!(0.03);
        }
    } else {
        // Lower confidence for NO bonds (tail risk)
        confidence -= dec!(0.10);
        
        // Slightly higher confidence if extremely cheap
        if price < dec!(0.02) {
            confidence += dec!(0.05);
        }
    }
    
    // Adjust based on market volume
    if market.volume > dec!(50000) {
        confidence += dec!(0.02);
    }
    
    confidence.min(dec!(0.95)).max(dec!(0.70))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Order, OrderBook};
    
    fn create_bond_market() -> Market {
        let end_date = Utc::now() + chrono::Duration::hours(12);
        Market {
            id: "bond-market".to_string(),
            condition_id: "0x789".to_string(),
            question: "Will the sun rise tomorrow?".to_string(),
            category: "Science".to_string(),
            volume: dec!(75000),
            outcomes: vec!["YES".to_string(), "NO".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.96), size: dec!(20000) }],
                    asks: vec![Order { price: dec!(0.97), size: dec!(20000) }],
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.03), size: dec!(10000) }],
                    asks: vec![Order { price: dec!(0.04), size: dec!(10000) }],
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
    fn test_yes_bond_detection() {
        let market = create_bond_market();
        let opportunities = scan(&market);
        
        // Should detect YES bond at 97¢ with >3% yield
        assert!(!opportunities.is_empty());
        
        let yes_opps: Vec<_> = opportunities.iter()
            .filter(|opp| opp.legs[0].outcome_idx == 0)
            .collect();
        
        assert!(!yes_opps.is_empty());
        let opp = &yes_opps[0];
        assert!(opp.profit_pct > dec!(1.0));
        assert_eq!(opp.strategy, StrategyType::HighProbabilityBond);
    }
    
    #[test]
    fn test_no_bond_detection() {
        let mut market = create_bond_market();
        market.question = "Will aliens invade Earth in 2024?".to_string();
        market.books[1].asks[0].price = dec!(0.02); // NO at 2¢
        market.books[1].bids[0].price = dec!(0.01);
        
        let opportunities = scan(&market);
        
        // Should detect NO bond for absurd outcome
        let no_opps: Vec<_> = opportunities.iter()
            .filter(|opp| opp.legs[0].outcome_idx == 1)
            .collect();
        
        assert!(!no_opps.is_empty());
        let opp = &no_opps[0];
        assert!(opp.profit_pct > dec!(100.0)); // Very high return for NO bond
    }
}
