use crate::types::{Market, ArbOpportunity, ArbLeg, StrategyType, Side};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy: Sum-of-Outcomes
/// If sum(best asks across all outcomes) < $1.00, buying all outcomes guarantees profit
/// since exactly one outcome resolves to $1.00.
pub fn scan(market: &Market) -> Vec<ArbOpportunity> {
    if !market.active || market.books.len() < 2 {
        return vec![];
    }

    let mut total_cost = Decimal::ZERO;
    let mut legs = Vec::new();
    let mut min_depth = dec!(999999);

    for (idx, book) in market.books.iter().enumerate() {
        let best_ask = match book.best_ask() {
            Some(p) if p > Decimal::ZERO => p,
            _ => return vec![],
        };
        total_cost += best_ask;

        let depth = book.total_depth(Side::Buy);
        if depth < min_depth {
            min_depth = depth;
        }

        let outcome_name = market.outcomes.get(idx)
            .cloned()
            .unwrap_or_else(|| format!("Outcome_{}", idx));

        legs.push(ArbLeg {
            outcome_idx: idx,
            outcome_name,
            price: best_ask,
            size: dec!(100),
            side: Side::Buy,
        });
    }

    // Profit exists when total cost < $1.00 (payout is always $1.00)
    if total_cost < dec!(1.0) && total_cost > Decimal::ZERO {
        let profit_pct = (dec!(1.0) - total_cost) / total_cost * dec!(100);

        // Only signal if profit > 0.5% (covers fees)
        if profit_pct > dec!(0.5) {
            return vec![ArbOpportunity {
                id: Uuid::new_v4(),
                market_id: market.id.clone(),
                market_title: market.question.clone(),
                strategy: StrategyType::SumOfOutcomes,
                details: format!(
                    "Combined ask cost ${:.4} → guaranteed $1.00 payout | {:.2}% edge",
                    total_cost, profit_pct
                ),
                profit_pct,
                cost: total_cost * dec!(100),
                slippage_pct: Decimal::ZERO,
                liquidity_depth: min_depth,
                confidence: dec!(95),
                timestamp: Utc::now(),
                legs,
                requires_convert: false,
                bundle_txs: vec![],
            }];
        }
    }

    vec![]
}
