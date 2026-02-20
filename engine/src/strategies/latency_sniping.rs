use crate::types::{Market, ArbOpportunity, ArbLeg, PendingTx, Side, StrategyType};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy 6: Latency-Based Sniping / Order Flow Reaction
/// Detect: Large mempool transaction, order book imbalance, sudden sentiment shift
/// Conditions: Edge >5%, liquidity >$50K, latency <60ms round trip
/// Take Profit: 3-6% trailing, exit within 45 seconds momentum fade
/// Stop Loss: 6-10%, max 2% capital per attempt, pause after 4 losses
/// Reality: 70-85% optimized success rate

pub fn scan(market: &Market, pending_txs: &[PendingTx]) -> Vec<ArbOpportunity> {
    let mut opportunities = Vec::new();
    
    if !market.active || market.outcomes.len() != 2 {
        return opportunities;
    }
    
    // Strategy 6A: Mempool-based sniping
    opportunities.extend(scan_mempool_snipes(market, pending_txs));
    
    // Strategy 6B: Order book imbalance detection
    opportunities.extend(scan_order_book_imbalance(market));
    
    // Strategy 6C: Sentiment shift reaction (would require sentiment feed)
    // opportunities.extend(scan_sentiment_shifts(market, sentiment_signals));
    
    opportunities
}

fn scan_mempool_snipes(market: &Market, pending_txs: &[PendingTx]) -> Vec<ArbOpportunity> {
    let mut opportunities = Vec::new();
    
    // Look for large pending transactions affecting this market
    for tx in pending_txs {
        // Only consider recent transactions (last 10 seconds)
        let age = (Utc::now() - tx.detected_at).num_milliseconds();
        if age > 10000 {
            continue;
        }
        
        // Check if transaction affects this market
        if let Some(ref tx_market_id) = tx.market_id {
            if tx_market_id != &market.id {
                continue;
            }
        } else {
            continue;
        }
        
        // Look for large buy orders that will move the market
        if tx.method == "buyShares" && tx.value_usd > dec!(25000) {
            // Large buy detected -> expect price to increase, snipe the other side
            let no_price = market.best_ask(1);
            let no_depth = market.books[1].total_depth(Side::Sell);
            
            if let (Some(price), depth) = (no_price, no_depth) {
                if depth > dec!(50000) && price < dec!(0.60) {
                    // Calculate expected price movement
                    let expected_move = estimate_price_impact(tx.value_usd, market.volume);
                    let profit_potential = expected_move / price * dec!(100);
                    
                    // Need >5% edge for sniping
                    if profit_potential > dec!(5.0) {
                        let opportunity = ArbOpportunity {
                            id: Uuid::new_v4(),
                            market_id: market.id.clone(),
                            market_title: market.question.clone(),
                            strategy: StrategyType::LatencySniping,
                            details: format!(
                                "Mempool snipe | Large ${} buy detected | Expected move: {}% | NO price: {} | Latency: {}ms",
                                tx.value_usd,
                                profit_potential,
                                price,
                                age
                            ),
                            profit_pct: profit_potential,
                            cost: price * dec!(2000), // Quick 2K position
                            slippage_pct: dec!(0.1), // Minimal slippage expected
                            liquidity_depth: depth,
                            confidence: calculate_sniping_confidence(tx, profit_potential),
                            timestamp: Utc::now(),
                            legs: vec![ArbLeg {
                                outcome_idx: 1,
                                outcome_name: market.outcomes[1].clone(),
                                price,
                                size: dec!(2000),
                                side: Side::Buy,
                            }],
                            requires_convert: false,
                            bundle_txs: vec![format!("MEMPOOL_SNIPE:{}", tx.tx_hash.clone())],
                        };
                        
                        opportunities.push(opportunity);
                    }
                }
            }
        }
        
        // Look for large sell orders
        if tx.method == "sellShares" && tx.value_usd > dec!(25000) {
            // Large sell detected -> expect price to decrease, snipe YES
            let yes_price = market.best_ask(0);
            let yes_depth = market.books[0].total_depth(Side::Sell);
            
            if let (Some(price), depth) = (yes_price, yes_depth) {
                if depth > dec!(50000) && price > dec!(0.40) {
                    let expected_move = estimate_price_impact(tx.value_usd, market.volume);
                    let profit_potential = expected_move / price * dec!(100);
                    
                    if profit_potential > dec!(5.0) {
                        let opportunity = ArbOpportunity {
                            id: Uuid::new_v4(),
                            market_id: market.id.clone(),
                            market_title: market.question.clone(),
                            strategy: StrategyType::LatencySniping,
                            details: format!(
                                "Mempool snipe | Large ${} sell detected | Expected move: {}% | YES price: {} | Latency: {}ms",
                                tx.value_usd,
                                profit_potential,
                                price,
                                age
                            ),
                            profit_pct: profit_potential,
                            cost: price * dec!(2000),
                            slippage_pct: dec!(0.1),
                            liquidity_depth: depth,
                            confidence: calculate_sniping_confidence(tx, profit_potential),
                            timestamp: Utc::now(),
                            legs: vec![ArbLeg {
                                outcome_idx: 0,
                                outcome_name: market.outcomes[0].clone(),
                                price,
                                size: dec!(2000),
                                side: Side::Buy,
                            }],
                            requires_convert: false,
                            bundle_txs: vec![format!("MEMPOOL_SNIPE:{}", tx.tx_hash.clone())],
                        };
                        
                        opportunities.push(opportunity);
                    }
                }
            }
        }
    }
    
    opportunities
}

fn scan_order_book_imbalance(market: &Market) -> Vec<ArbOpportunity> {
    let mut opportunities = Vec::new();
    
    // Calculate order book imbalance for both outcomes
    for (outcome_idx, book) in market.books.iter().enumerate() {
        let bid_depth = book.total_depth(Side::Buy);
        let ask_depth = book.total_depth(Side::Sell);
        
        // Significant imbalance: bid depth > 3x ask depth (pressure up)
        if bid_depth > ask_depth * dec!(3) && ask_depth > dec!(25000) {
            let best_ask = book.best_ask();
            let best_bid = book.best_bid();
            
            if let (Some(ask_price), Some(bid_price)) = (best_ask, best_bid) {
                let spread = (ask_price - bid_price) / bid_price * dec!(100);
                
                // Tight spread indicates active market
                if spread < dec!(0.5) {
                    // Expected price increase due to buying pressure
                    let expected_move = (bid_depth / ask_depth - dec!(1)) * dec!(2); // Rough estimate
                    let profit_potential = expected_move / ask_price * dec!(100);
                    
                    if profit_potential > dec!(3.0) {
                        let opportunity = ArbOpportunity {
                            id: Uuid::new_v4(),
                            market_id: market.id.clone(),
                            market_title: market.question.clone(),
                            strategy: StrategyType::LatencySniping,
                            details: format!(
                                "Order book imbalance | Bid depth ${} vs Ask ${} | Expected move: {}% | Price: {}",
                                bid_depth, ask_depth, profit_potential, ask_price
                            ),
                            profit_pct: profit_potential,
                            cost: ask_price * dec!(1500),
                            slippage_pct: spread,
                            liquidity_depth: ask_depth,
                            confidence: calculate_imbalance_confidence(bid_depth, ask_depth),
                            timestamp: Utc::now(),
                            legs: vec![ArbLeg {
                                outcome_idx,
                                outcome_name: market.outcomes[outcome_idx].clone(),
                                price: ask_price,
                                size: dec!(1500),
                                side: Side::Buy,
                            }],
                            requires_convert: false,
                            bundle_txs: vec![format!("IMBALANCE_SNIPE:{}", market.id)],
                        };
                        
                        opportunities.push(opportunity);
                    }
                }
            }
        }
        
        // Significant imbalance: ask depth > 3x bid depth (pressure down)
        if ask_depth > bid_depth * dec!(3) && bid_depth > dec!(25000) {
            let best_ask = book.best_ask();
            let best_bid = book.best_bid();
            
            if let (Some(ask_price), Some(bid_price)) = (best_ask, best_bid) {
                let spread = (ask_price - bid_price) / bid_price * dec!(100);
                
                if spread < dec!(0.5) {
                    // For downward pressure, we want to buy the OTHER outcome
                    let other_idx = 1 - outcome_idx;
                    let other_book = &market.books[other_idx];
                    let other_ask = other_book.best_ask();
                    let other_depth = other_book.total_depth(Side::Sell);
                    
                    if let (Some(other_price)) = (other_ask) {
                        if other_depth > dec!(25000) {
                            let expected_move = (ask_depth / bid_depth - dec!(1)) * dec!(1.5);
                            let profit_potential = expected_move / other_price * dec!(100);
                            
                            if profit_potential > dec!(3.0) {
                                let opportunity = ArbOpportunity {
                                    id: Uuid::new_v4(),
                                    market_id: market.id.clone(),
                                    market_title: market.question.clone(),
                                    strategy: StrategyType::LatencySniping,
                                    details: format!(
                                        "Counter-imbalance snipe | Ask depth ${} vs Bid ${} | Expected move: {}% | Price: {}",
                                        ask_depth, bid_depth, profit_potential, other_price
                                    ),
                                    profit_pct: profit_potential,
                                    cost: other_price * dec!(1500),
                                    slippage_pct: spread,
                                    liquidity_depth: other_depth,
                                    confidence: calculate_imbalance_confidence(ask_depth, bid_depth),
                                    timestamp: Utc::now(),
                                    legs: vec![ArbLeg {
                                        outcome_idx: other_idx,
                                        outcome_name: market.outcomes[other_idx].clone(),
                                        price: other_price,
                                        size: dec!(1500),
                                        side: Side::Buy,
                                    }],
                                    requires_convert: false,
                                    bundle_txs: vec![format!("COUNTER_IMBALANCE:{}", market.id)],
                                };
                                
                                opportunities.push(opportunity);
                            }
                        }
                    }
                }
            }
        }
    }
    
    opportunities
}

fn estimate_price_impact(transaction_value: Decimal, market_volume: Decimal) -> Decimal {
    // Simple price impact model: impact = sqrt(transaction_value / market_volume) * base_impact
    let ratio = transaction_value / market_volume;
    let base_impact = dec!(0.02); // 2% base impact
    
    // Cap impact at 15%
    (ratio.sqrt() * base_impact * dec!(100)).min(dec!(15))
}

fn calculate_sniping_confidence(tx: &PendingTx, profit_potential: Decimal) -> Decimal {
    let mut confidence = dec!(0.75);
    
    // Higher confidence for larger transactions (more predictable impact)
    if tx.value_usd > dec!(50000) {
        confidence += dec!(0.05);
    }
    
    // Higher confidence for higher profit potential
    if profit_potential > dec!(8.0) {
        confidence += dec!(0.05);
    }
    
    // Lower confidence for older transactions (might be already priced in)
    let age = (Utc::now() - tx.detected_at).num_milliseconds();
    if age > 5000 {
        confidence -= dec!(0.10);
    }
    
    confidence.min(dec!(0.90)).max(dec!(0.60))
}

fn calculate_imbalance_confidence(bid_depth: Decimal, ask_depth: Decimal) -> Decimal {
    let mut confidence = dec!(0.70);
    
    let imbalance_ratio = bid_depth.max(ask_depth) / bid_depth.min(ask_depth);
    
    // Higher confidence for stronger imbalances
    if imbalance_ratio > dec!(5) {
        confidence += dec!(0.10);
    } else if imbalance_ratio > dec!(3) {
        confidence += dec!(0.05);
    }
    
    // Higher confidence for deeper books (more sustainable pressure)
    let min_depth = bid_depth.min(ask_depth);
    if min_depth > dec!(50000) {
        confidence += dec!(0.05);
    }
    
    confidence.min(dec!(0.85)).max(dec!(0.65))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{Order, OrderBook};
    
    fn create_liquid_market() -> Market {
        Market {
            id: "liquid-market".to_string(),
            condition_id: "0xabc".to_string(),
            question: "Will BTC hit $100k this month?".to_string(),
            category: "Crypto".to_string(),
            volume: dec!(200000),
            outcomes: vec!["YES".to_string(), "NO".to_string()],
            books: vec![
                OrderBook {
                    bids: vec![Order { price: dec!(0.45), size: dec!(80000) }], // High bid depth
                    asks: vec![Order { price: dec!(0.46), size: dec!(20000) }], // Low ask depth
                },
                OrderBook {
                    bids: vec![Order { price: dec!(0.53), size: dec!(20000) }],
                    asks: vec![Order { price: dec!(0.54), size: dec!(30000) }],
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
    fn test_order_book_imbalance_detection() {
        let market = create_liquid_market();
        let opportunities = scan(&market, &[]);
        
        // Should detect imbalance in YES book (80K vs 20K)
        assert!(!opportunities.is_empty());
        
        let opp = &opportunities[0];
        assert_eq!(opp.strategy, StrategyType::LatencySniping);
        assert!(opp.profit_pct > dec!(1.0));
        assert_eq!(opp.legs[0].outcome_idx, 0); // Should buy YES
    }
    
    #[test]
    fn test_mempool_sniping() {
        let market = create_liquid_market();
        let pending_tx = PendingTx {
            tx_hash: "0x123".to_string(),
            from: "0xabc".to_string(),
            to: "0xdef".to_string(),
            value_usd: dec!(30000),
            method: "buyShares".to_string(),
            market_id: Some("liquid-market".to_string()),
            detected_at: Utc::now(),
        };
        
        let opportunities = scan(&market, &[pending_tx]);
        
        // Should detect sniping opportunity
        assert!(!opportunities.is_empty());
        
        let snipe_opps: Vec<_> = opportunities.iter()
            .filter(|opp| opp.details.contains("Mempool snipe"))
            .collect();
        
        assert!(!snipe_opps.is_empty());
        let opp = &snipe_opps[0];
        assert_eq!(opp.legs[0].outcome_idx, 1); // Should buy NO (counter to large buy)
    }
}
