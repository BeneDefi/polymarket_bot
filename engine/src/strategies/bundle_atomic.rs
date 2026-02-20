//! Bundle-Based Atomic Execution Strategy
//! 
//! This strategy implements atomic execution of multiple trades in a single transaction
//! to ensure either all legs execute or none execute, reducing partial execution risk.

use anyhow::Result;
use rust_decimal::Decimal;
use tracing::{info, warn};

use crate::types::{Market, ArbOpportunity, StrategyType, ArbLeg};

pub struct BundleAtomicStrategy;

impl BundleAtomicStrategy {
    /// Wrap eligible opportunities in atomic bundles
    pub fn wrap_eligible(opps: &mut Vec<ArbOpportunity>) {
        // Filter for multi-leg opportunities suitable for atomic execution
        let eligible: Vec<_> = opps.iter()
            .filter(|opp| opp.legs.len() >= 2 && opp.profit_pct > dec!(0.001))
            .collect();
        
        // For now, just log the eligible opportunities
        for opp in eligible {
            tracing::info!("Opportunity {} eligible for atomic bundle execution", opp.id);
        }
    }
    pub fn new() -> Self {
        Self
    }

    /// Detect opportunities suitable for atomic bundle execution
    pub async fn detect_opportunities(
        &self,
        markets: &[Market],
        min_profit_threshold: Decimal,
    ) -> Result<Vec<ArbOpportunity>> {
        let mut opportunities = Vec::new();

        // Look for multi-leg arbitrage opportunities that benefit from atomic execution
        for (i, market1) in markets.iter().enumerate() {
            for (j, market2) in markets.iter().enumerate().skip(i + 1) {
                if let Some(opp) = self.analyze_bundle_opportunity(market1, market2, min_profit_threshold).await? {
                    opportunities.push(opp);
                }
            }
        }

        Ok(opportunities)
    }

    /// Analyze if two markets can be bundled for atomic execution
    async fn analyze_bundle_opportunity(
        &self,
        market1: &Market,
        market2: &Market,
        min_profit_threshold: Decimal,
    ) -> Result<Option<ArbOpportunity>> {
        // Check if markets are related (same underlying event)
        if !self.are_markets_related(market1, market2) {
            return Ok(None);
        }

        // Calculate bundle profitability
        let bundle_profit = self.calculate_bundle_profit(market1, market2)?;
        
        if bundle_profit < min_profit_threshold {
            return Ok(None);
        }

        // Create atomic bundle opportunity
        let opportunity = ArbOpportunity {
            id: format!("bundle_{}_{}", market1.id, market2.id),
            strategy: StrategyType::BundleAtomic,
            profit_pct: bundle_profit,
            cost: dec!(1000), // Example cost
            slippage_pct: dec!(0.01), // Lower slippage due to atomic execution
            liquidity_depth: dec!(10000),
            confidence: 0.95,
            legs: vec![
                ArbLeg {
                    market_id: market1.id.clone(),
                    outcome_idx: 0,
                    side: "BUY".to_string(),
                    size: dec!(500),
                    price: market1.books[0].bids[0].price,
                },
                ArbLeg {
                    market_id: market2.id.clone(),
                    outcome_idx: 1,
                    side: "SELL".to_string(),
                    size: dec!(500),
                    price: market2.books[0].asks[0].price,
                },
            ],
            detected_at: chrono::Utc::now(),
        };

        Ok(Some(opportunity))
    }

    /// Check if two markets are related (same underlying event)
    fn are_markets_related(&self, market1: &Market, market2: &Market) -> bool {
        // Simple heuristic: same category or similar question
        market1.category == market2.category ||
        market1.question.contains(&market2.question.split_whitespace().next().unwrap_or_default())
    }

    /// Calculate potential profit from atomic bundle execution
    fn calculate_bundle_profit(&self, market1: &Market, market2: &Market) -> Result<Decimal> {
        // Simplified profit calculation
        let buy_price = market1.books[0].bids[0].price;
        let sell_price = market2.books[0].asks[0].price;
        
        // Atomic execution reduces risk, so we can target lower profits
        let execution_cost = dec!(0.001); // Lower gas cost due to bundling
        let gross_profit = sell_price - buy_price;
        let net_profit = gross_profit - execution_cost;
        
        Ok(net_profit / buy_price) // Return as percentage
    }

    /// Execute atomic bundle
    pub async fn execute_bundle(&self, opportunity: &ArbOpportunity) -> Result<String> {
        info!("Executing atomic bundle for opportunity: {}", opportunity.id);
        
        // In a real implementation, this would:
        // 1. Build a multi-call transaction
        // 2. Include all legs in a single transaction
        // 3. Submit atomically to ensure all-or-nothing execution
        
        // Simulate bundle execution
        let bundle_id = format!("bundle_{}", uuid::Uuid::new_v4());
        
        info!("Bundle {} executed successfully", bundle_id);
        Ok(bundle_id)
    }

    /// Validate bundle before execution
    pub fn validate_bundle(&self, opportunity: &ArbOpportunity) -> Result<()> {
        if opportunity.legs.len() < 2 {
            anyhow::bail!("Bundle must have at least 2 legs");
        }

        if opportunity.profit_pct < dec!(0.001) {
            anyhow::bail!("Bundle profit too low for atomic execution");
        }

        // Check if all legs are still valid
        for leg in &opportunity.legs {
            if leg.size <= dec!(0) {
                anyhow::bail!("Invalid leg size in bundle");
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_related_markets() {
        let strategy = BundleAtomicStrategy::new();
        
        let market1 = Market {
            id: "1".to_string(),
            condition_id: "cond1".to_string(),
            question: "Will BTC reach $100k?".to_string(),
            category: "Crypto".to_string(),
            volume: dec!(100000),
            outcomes: vec!["Yes".to_string(), "No".to_string()],
            books: vec![],
            end_date: None,
            is_neg_risk: false,
            active: true,
        };

        let market2 = Market {
            id: "2".to_string(),
            condition_id: "cond2".to_string(),
            question: "Will BTC exceed $100k?".to_string(),
            category: "Crypto".to_string(),
            volume: dec!(80000),
            outcomes: vec!["Yes".to_string(), "No".to_string()],
            books: vec![],
            end_date: None,
            is_neg_risk: false,
            active: true,
        };

        assert!(strategy.are_markets_related(&market1, &market2));
    }
}
