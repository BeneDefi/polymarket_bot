pub mod single_market_arb;
pub mod cross_conditional_arb;
pub mod multi_outcome_arb;
pub mod neg_risk_convert;
pub mod high_probability_bond;
pub mod latency_sniping;
pub mod intra_market_mispricing;
pub mod end_stage_resolution_timing;
pub mod bundle_atomic;

use crate::types::{Market, ArbOpportunity, PendingTx, SentimentSignal};

pub struct StrategyManager;

impl StrategyManager {
    /// Run all strategies against a market and return found opportunities
    pub fn scan_market(
        market: &Market,
        pending_txs: &[PendingTx],
        sentiment: &[SentimentSignal],
    ) -> Vec<ArbOpportunity> {
        let mut opps = Vec::new();

        // Strategy 1: Single-Market Arbitrage (YES + NO < 1.00)
        opps.extend(single_market_arb::scan(market));

        // Strategy 2: Cross-Conditional Arbitrage (related markets)
        opps.extend(cross_conditional_arb::scan(market));

        // Strategy 3: Multi-Outcome Arbitrage (3+ outcomes sum < 1)
        opps.extend(multi_outcome_arb::scan(market));

        // Strategy 4: NegRisk CONVERT (highest structural edge)
        opps.extend(neg_risk_convert::scan(market));

        // Strategy 5: High-Probability Bond (95-99¢ YES or <5¢ NO)
        opps.extend(high_probability_bond::scan(market));

        // Strategy 6: Latency-Based Sniping (mempool/order flow)
        opps.extend(latency_sniping::scan(market, pending_txs));

        // Strategy 7: Intra-Market Mispricing (sum ≠ 1, >4% deviation)
        opps.extend(intra_market_mispricing::scan(market));

        // Strategy 8: End-Stage Resolution Timing (>97% certainty, <24h)
        opps.extend(end_stage_resolution_timing::scan(market));

        opps
    }

    /// Post-process: wrap qualifying multi-leg ops in atomic bundles (Strategy 4)
    pub fn build_bundles(opps: &mut Vec<ArbOpportunity>) {
        // For now, just log eligible opportunities
        for opp in opps.iter().filter(|opp| opp.legs.len() >= 2 && opp.profit_pct > dec!(0.001)) {
            tracing::info!("Opportunity {} eligible for atomic bundle execution", opp.id);
        }
    }
}
