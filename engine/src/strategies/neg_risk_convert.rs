use crate::types::{Market, ArbOpportunity, ArbLeg, StrategyType, Side};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use uuid::Uuid;

/// Strategy #5: NegRisk CONVERT — Highest Edge (99%+ atomic)
///
/// For NegRisk multi-outcome markets (e.g., "Who will win the election?"),
/// each outcome has a complementary NO token. If we buy all NO tokens cheaply:
///   sum(NO prices) < $1.00
/// Then call NegRiskAdapter.CONVERT on-chain to collapse all NOs into a guaranteed
/// $1.00 payout (since all NOs except the winner pay $1.00, but CONVERT atomically
/// converts the position).
///
/// Flow:
///   1. Buy NO on every outcome where NO ask is cheap
///   2. Call CONVERT → receive (N-1) * $1.00 worth of YES tokens
///   3. Sell the YES tokens immediately or hold to resolution
///
/// Edge: If sum(NO asks) < (N-1) * $1.00, profit = (N-1) - sum(NO asks)
pub fn scan(market: &Market) -> Vec<ArbOpportunity> {
    // Only applies to NegRisk markets with 3+ outcomes
    if !market.is_neg_risk || !market.active || market.books.len() < 3 {
        return vec![];
    }

    let n = market.books.len();

    // In NegRisk markets, each outcome book has:
    //   - YES side (buy YES = bet on this outcome)
    //   - NO side (buy NO = bet against this outcome)
    // The NO price ≈ 1 - YES price
    // We compute implied NO ask from the YES bid: NO_ask = 1 - YES_bid

    let mut no_costs = Vec::new();
    let mut legs = Vec::new();
    let mut total_no_cost = Decimal::ZERO;
    let mut min_depth = dec!(999999);

    for (idx, book) in market.books.iter().enumerate() {
        // NO ask ≈ complement of YES bid
        // If YES bid = 0.40, then NO ask ≈ 0.60
        let yes_bid = book.best_bid().unwrap_or(Decimal::ZERO);
        let yes_ask = book.best_ask().unwrap_or(dec!(1));
        
        // NO ask is what we pay to buy the NO token
        let no_ask = dec!(1) - yes_bid;
        
        if no_ask <= Decimal::ZERO || no_ask >= dec!(1) {
            return vec![];
        }

        let depth = book.total_depth(Side::Sell);
        if depth < min_depth { min_depth = depth; }

        no_costs.push(no_ask);
        total_no_cost += no_ask;

        let outcome_name = market.outcomes.get(idx)
            .cloned()
            .unwrap_or_else(|| format!("Outcome_{}", idx));

        legs.push(ArbLeg {
            outcome_idx: idx,
            outcome_name: format!("NO_{}", outcome_name),
            price: no_ask,
            size: dec!(100),
            side: Side::Buy,
        });
    }

    // CONVERT payout: buying NO on all N outcomes and converting gives us
    // (N-1) * amount in USDC (since exactly one outcome resolves YES, 
    // making N-1 NO tokens worth $1.00 each)
    let payout = Decimal::from(n as u64 - 1) * dec!(100); // For 100 units
    let cost = total_no_cost * dec!(100);

    if cost < payout && cost > Decimal::ZERO {
        let profit = payout - cost;
        let profit_pct = profit / cost * dec!(100);

        // Require >1% edge after fees (~0.5% per side)
        if profit_pct > dec!(1.0) {
            return vec![ArbOpportunity {
                id: Uuid::new_v4(),
                market_id: market.id.clone(),
                market_title: market.question.clone(),
                strategy: StrategyType::NegRiskConvert,
                details: format!(
                    "Buy all {} NOs @ ${:.4} total → CONVERT → ${:.2} payout | {:.2}% edge | NegRiskAdapter.convertPositions",
                    n, total_no_cost, payout / dec!(100), profit_pct
                ),
                profit_pct,
                cost,
                slippage_pct: Decimal::ZERO,
                liquidity_depth: min_depth,
                confidence: dec!(99), // Atomic on-chain = near-certain
                timestamp: Utc::now(),
                legs,
                requires_convert: true,
                bundle_txs: vec![
                    format!("BUY_ALL_NOS:{}", market.id),
                    format!("CONVERT:{}", market.neg_risk_market_id.as_deref().unwrap_or(&market.id)),
                ],
            }];
        }
    }

    vec![]
}
