use crate::types::{Market, ArbOpportunity, ArbLeg, StrategyType, Side};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy #2: Intra-Market Rebalancing
/// When sum(best asks) deviates >4% from $1.00, the mispricing creates a directional edge.
/// Buy underpriced outcomes and sell overpriced ones within the same market.
/// Uses FOK (Fill-or-Kill) multi-leg building — atomic-or-reject.
pub fn scan(market: &Market) -> Vec<ArbOpportunity> {
    if !market.active || market.books.len() < 2 {
        return vec![];
    }

    // Calculate implied probability sum from mid prices
    let mut sum_mid = Decimal::ZERO;
    let mut mids = Vec::new();

    for book in &market.books {
        let bid = book.best_bid().unwrap_or(Decimal::ZERO);
        let ask = book.best_ask().unwrap_or(dec!(1));
        let mid = (bid + ask) / dec!(2);
        mids.push(mid);
        sum_mid += mid;
    }

    if sum_mid.is_zero() {
        return vec![];
    }

    // Deviation from fair value ($1.00)
    let deviation = (sum_mid - dec!(1.0)).abs() / dec!(1.0) * dec!(100);

    // Only trigger on >4% deviation (covers fees + slippage)
    if deviation < dec!(4.0) {
        return vec![];
    }

    let mut legs = Vec::new();
    let mut total_cost = Decimal::ZERO;
    let mut min_depth = dec!(999999);

    for (idx, book) in market.books.iter().enumerate() {
        let mid = mids[idx];
        let fair_value = mid / sum_mid; // Normalized fair probability

        let best_ask = book.best_ask().unwrap_or(dec!(1));
        let best_bid = book.best_bid().unwrap_or(Decimal::ZERO);
        let depth = book.total_depth(Side::Buy);
        if depth < min_depth { min_depth = depth; }

        let outcome_name = market.outcomes.get(idx)
            .cloned()
            .unwrap_or_else(|| format!("Outcome_{}", idx));

        // Buy if current ask is below fair value (underpriced)
        if best_ask < fair_value * dec!(0.95) {
            legs.push(ArbLeg {
                outcome_idx: idx,
                outcome_name,
                price: best_ask,
                size: dec!(100),
                side: Side::Buy,
            });
            total_cost += best_ask * dec!(100);
        }
        // Sell if current bid is above fair value (overpriced)
        else if best_bid > fair_value * dec!(1.05) {
            legs.push(ArbLeg {
                outcome_idx: idx,
                outcome_name,
                price: best_bid,
                size: dec!(100),
                side: Side::Sell,
            });
            // Selling generates proceeds
            total_cost -= best_bid * dec!(100);
        }
    }

    if legs.len() >= 2 {
        let profit_pct = if total_cost != Decimal::ZERO {
            (total_cost.abs() / dec!(100)) * dec!(100) // Simplified P&L estimate
        } else {
            deviation
        };

        return vec![ArbOpportunity {
            id: Uuid::new_v4(),
            market_id: market.id.clone(),
            market_title: market.question.clone(),
            strategy: StrategyType::IntraMarketRebalance,
            details: format!(
                "Market deviation {:.2}% from fair value | {} legs | FOK multi-leg atomic",
                deviation, legs.len()
            ),
            profit_pct: deviation,
            cost: total_cost.abs(),
            slippage_pct: Decimal::ZERO,
            liquidity_depth: min_depth,
            confidence: dec!(80),
            timestamp: Utc::now(),
            legs,
            requires_convert: false,
            bundle_txs: vec![],
        }];
    }

    vec![]
}
