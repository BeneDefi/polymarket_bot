use crate::types::{Order, ArbOpportunity, ArbLeg, OrderBook, Market, StrategyType, Side};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use anyhow::{Result, bail};
use chrono::Utc;
use std::collections::HashMap;

pub struct RiskEngine {
    // Core risk parameters
    pub max_slippage: Decimal,
    pub min_profit_threshold: Decimal,
    pub max_exposure_per_trade: Decimal,
    pub max_position_pct: Decimal,
    
    // Advanced risk controls
    pub daily_drawdown_limit: f64,
    pub max_concurrent_trades: usize,
    pub strategy_exposure_limits: HashMap<StrategyType, Decimal>,
    pub category_exposure_limits: HashMap<String, Decimal>,
    
    // Risk state tracking
    pub daily_pnl: Decimal,
    pub daily_volume: Decimal,
    pub active_positions: HashMap<String, Decimal>,
    pub recent_failures: Vec<String>,
    pub last_risk_check: chrono::DateTime<Utc>,
}

impl RiskEngine {
    pub fn new() -> Self {
        let mut strategy_limits = HashMap::new();
        strategy_limits.insert(StrategyType::SingleMarketArbitrage, dec!(0.03)); // 3% max
        strategy_limits.insert(StrategyType::CrossConditionalArbitrage, dec!(0.02)); // 2% max
        strategy_limits.insert(StrategyType::MultiOutcomeArbitrage, dec!(0.04)); // 4% max
        strategy_limits.insert(StrategyType::NegRiskConvert, dec!(0.05)); // 5% max (highest edge)
        strategy_limits.insert(StrategyType::HighProbabilityBond, dec!(0.04)); // 4% max
        strategy_limits.insert(StrategyType::LatencySniping, dec!(0.02)); // 2% max (risky)
        strategy_limits.insert(StrategyType::IntraMarketMispricing, dec!(0.03)); // 3% max
        strategy_limits.insert(StrategyType::EndStageResolutionTiming, dec!(0.04)); // 4% max
        strategy_limits.insert(StrategyType::BundleAtomic, dec!(0.05)); // 5% max
        
        let mut category_limits = HashMap::new();
        category_limits.insert("Crypto".to_string(), dec!(0.10)); // 10% max in crypto
        category_limits.insert("Politics".to_string(), dec!(0.08)); // 8% max in politics
        category_limits.insert("Sports".to_string(), dec!(0.06)); // 6% max in sports
        category_limits.insert("Economics".to_string(), dec!(0.08)); // 8% max in economics
        
        Self {
            max_slippage: dec!(0.005), // 0.5% (tighter for production)
            min_profit_threshold: dec!(0.01), // 1% minimum
            max_exposure_per_trade: dec!(5000.0), // $5000 per trade
            max_position_pct: dec!(0.03), // 3% max position size
            daily_drawdown_limit: 15.0, // 15% daily drawdown limit
            max_concurrent_trades: 10, // Max 10 concurrent trades
            strategy_exposure_limits: strategy_limits,
            category_exposure_limits: category_limits,
            daily_pnl: Decimal::ZERO,
            daily_volume: Decimal::ZERO,
            active_positions: HashMap::new(),
            recent_failures: Vec::new(),
            last_risk_check: Utc::now(),
        }
    }

    pub fn validate_opportunity(&self, opp: &ArbOpportunity, market: &Market) -> Result<RiskValidation> {
        let mut validation = RiskValidation::new();
        
        // 1. Basic profitability check
        if opp.profit_pct < self.min_profit_threshold {
            validation.add_failure(format!(
                "Profit {}% below threshold {}%", 
                opp.profit_pct, 
                self.min_profit_threshold * dec!(100)
            ));
        }
        
        // 2. Exposure limits
        if opp.cost > self.max_exposure_per_trade {
            validation.add_failure(format!(
                "Trade cost ${} exceeds max exposure ${}", 
                opp.cost, 
                self.max_exposure_per_trade
            ));
        }
        
        // 3. Position size limits
        let position_pct = opp.cost / dec!(100000); // Assuming $100K capital
        if position_pct > self.max_position_pct {
            validation.add_failure(format!(
                "Position {}% exceeds max {}%", 
                position_pct * dec!(100), 
                self.max_position_pct * dec!(100)
            ));
        }
        
        // 4. Strategy-specific limits
        if let Some(&strategy_limit) = self.strategy_exposure_limits.get(&opp.strategy) {
            if position_pct > strategy_limit {
                validation.add_failure(format!(
                    "Strategy position {}% exceeds limit {}%", 
                    position_pct * dec!(100), 
                    strategy_limit * dec!(100)
                ));
            }
        }
        
        // 5. Category exposure limits
        if let Some(&category_limit) = self.category_exposure_limits.get(&market.category) {
            let current_category_exposure = self.active_positions
                .iter()
                .filter(|(id, _)| id.starts_with(&market.category))
                .map(|(_, amount)| *amount)
                .sum::<Decimal>()
                + opp.cost;
                
            let category_pct = current_category_exposure / dec!(100000);
            if category_pct > category_limit {
                validation.add_failure(format!(
                    "Category exposure {}% exceeds limit {}%", 
                    category_pct * dec!(100), 
                    category_limit * dec!(100)
                ));
            }
        }
        
        // 6. Slippage and liquidity validation
        self.validate_slippage_and_liquidity(opp, market, &mut validation)?;
        
        // 7. Market-specific risk checks
        self.validate_market_risks(opp, market, &mut validation)?;
        
        // 8. Timing and execution risks
        self.validate_timing_risks(opp, market, &mut validation)?;
        
        // 9. Concentration risk
        self.validate_concentration_risk(opp, market, &mut validation)?;
        
        // 10. Recent failure pattern analysis
        self.validate_failure_patterns(opp, &mut validation)?;
        
        if validation.is_valid() {
            Ok(validation)
        } else {
            bail!("Risk validation failed: {}", validation.get_failure_summary())
        }
    }

    fn validate_slippage_and_liquidity(
        &self, 
        opp: &ArbOpportunity, 
        market: &Market, 
        validation: &mut RiskValidation
    ) -> Result<()> {
        for leg in &opp.legs {
            let book = &market.books[leg.outcome_idx];
            let vwap = self.calculate_vwap(book, leg.size, leg.side)?;
            
            let slippage = match leg.side {
                Side::Buy => (vwap - leg.price) / leg.price,
                Side::Sell => (leg.price - vwap) / leg.price,
            };

            if slippage > self.max_slippage {
                validation.add_failure(format!(
                    "Slippage {}% on leg {} exceeds max {}%", 
                    slippage * dec!(100), 
                    leg.outcome_name, 
                    self.max_slippage * dec!(100)
                ));
            }
            
            // Check minimum liquidity
            let required_liquidity = leg.size * dec!(2); // 2x position size
            let available_liquidity = book.total_depth(match leg.side {
                Side::Buy => Side::Sell,
                Side::Sell => Side::Buy,
            });
            
            if available_liquidity < required_liquidity {
                validation.add_failure(format!(
                    "Insufficient liquidity for {}: ${} available, ${} required",
                    leg.outcome_name,
                    available_liquidity,
                    required_liquidity
                ));
            }
        }
        Ok(())
    }
    
    fn validate_market_risks(
        &self, 
        opp: &ArbOpportunity, 
        market: &Market, 
        validation: &mut RiskValidation
    ) -> Result<()> {
        // Check if market is close to resolution (time risk)
        if let Some(end_date) = market.end_date {
            let time_to_end = (end_date - Utc::now()).num_hours();
            
            // Extra caution for very short timeframes
            if time_to_end < 1.0 && opp.strategy != StrategyType::EndStageResolutionTiming {
                validation.add_warning(
                    "Market resolves in <1 hour, high execution risk".to_string()
                );
            }
            
            // Avoid markets with excessive time for complex strategies
            if time_to_end > 720.0 && opp.strategy == StrategyType::LatencySniping {
                validation.add_failure(
                    "Latency sniping not suitable for long-duration markets".to_string()
                );
            }
        }
        
        // Check market volume
        if market.volume < dec!(10000) {
            validation.add_failure(
                "Market volume ${} below minimum $10,000".to_string()
            );
        }
        
        // Strategy-specific market checks
        match opp.strategy {
            StrategyType::NegRiskConvert => {
                if !market.is_neg_risk {
                    validation.add_failure(
                        "NegRisk CONVERT requires NegRisk market".to_string()
                    );
                }
            }
            StrategyType::HighProbabilityBond => {
                if market.end_date.is_none() {
                    validation.add_failure(
                        "Bond strategy requires defined end date".to_string()
                    );
                }
            }
            StrategyType::LatencySniping => {
                if market.volume < dec!(50000) {
                    validation.add_failure(
                        "Latency sniping requires high-volume market".to_string()
                    );
                }
            }
            _ => {} // No specific checks for other strategies
        }
        
        Ok(())
    }
    
    fn validate_timing_risks(
        &self, 
        opp: &ArbOpportunity, 
        market: &Market, 
        validation: &mut RiskValidation
    ) -> Result<()> {
        // Check for recent failures in same market
        let market_failures = self.recent_failures
            .iter()
            .filter(|failure| failure.contains(&market.id))
            .count();
            
        if market_failures >= 3 {
            validation.add_failure(
                format!("Too many recent failures in market {}", market.id)
            );
        } else if market_failures >= 1 {
            validation.add_warning(
                format!("Recent failures in market {}, proceed with caution", market.id)
            );
        }
        
        // Check for concentration in same strategy
        let strategy_failures = self.recent_failures
            .iter()
            .filter(|failure| failure.contains(&opp.strategy.to_string()))
            .count();
            
        if strategy_failures >= 5 {
            validation.add_failure(
                format!("Strategy {} experiencing high failure rate", opp.strategy)
            );
        }
        
        Ok(())
    }
    
    fn validate_concentration_risk(
        &self, 
        opp: &ArbOpportunity, 
        market: &Market, 
        validation: &mut RiskValidation
    ) -> Result<()> {
        // Check total exposure across all active positions
        let total_exposure = self.active_positions.values().sum::<Decimal>() + opp.cost;
        let total_exposure_pct = total_exposure / dec!(100000); // Assuming $100K capital
        
        if total_exposure_pct > dec!(0.20) { // 20% max total exposure
            validation.add_failure(
                format!(
                    "Total exposure {}% exceeds 20% limit", 
                    total_exposure_pct * dec!(100)
                )
            );
        } else if total_exposure_pct > dec!(0.15) { // 15% warning threshold
            validation.add_warning(
                format!(
                    "Total exposure {}% approaching limit", 
                    total_exposure_pct * dec!(100)
                )
            );
        }
        
        Ok(())
    }
    
    fn validate_failure_patterns(
        &self, 
        opp: &ArbOpportunity, 
        validation: &mut RiskValidation
    ) -> Result<()> {
        // Check for pattern of recent failures
        let recent_failure_count = self.recent_failures.len();
        
        if recent_failure_count >= 10 {
            validation.add_failure(
                "High recent failure count, system risk elevated".to_string()
            );
        } else if recent_failure_count >= 5 {
            validation.add_warning(
                "Elevated recent failure count".to_string()
            );
        }
        
        Ok(())
    }
    
    fn calculate_vwap(&self, book: &OrderBook, size_needed: Decimal, side: Side) -> Result<Decimal> {
        let mut remaining = size_needed;
        let mut total_cost = dec!(0);
        
        let orders = match side {
            Side::Buy => &book.asks,
            Side::Sell => &book.bids,
        };

        for order in orders {
            let fillable = remaining.min(order.size);
            total_cost += fillable * order.price;
            remaining -= fillable;

            if remaining <= dec!(0) {
                return Ok(total_cost / size_needed);
            }
        }

        bail!("Insufficient liquidity in orderbook to fill {}", size_needed)
    }
    
    // Risk management methods
    pub fn record_execution(&mut self, market_id: &str, cost: Decimal, success: bool) {
        if success {
            self.daily_pnl += cost * dec!(0.02); // Approximate profit
            self.daily_volume += cost;
            self.active_positions.insert(market_id.to_string(), cost);
        } else {
            self.recent_failures.push(format!(
                "Failed trade in {} at {} - Strategy: {:?}",
                market_id,
                Utc::now().to_rfc3339(),
                "Unknown" // Would pass strategy in real implementation
            ));
            
            // Keep only recent failures (last 24 hours)
            if self.recent_failures.len() > 50 {
                self.recent_failures.remove(0);
            }
        }
        
        self.last_risk_check = Utc::now();
    }
    
    pub fn check_daily_limits(&self) -> Result<()> {
        // Check daily drawdown
        let daily_drawdown_pct = if self.daily_pnl < Decimal::ZERO {
            (self.daily_pnl.abs() / dec!(100000)) * dec!(100)
        } else {
            Decimal::ZERO
        };
        
        if daily_drawdown_pct > self.daily_drawdown_limit {
            bail!(
                "Daily drawdown {}% exceeds limit {}%", 
                daily_drawdown_pct, 
                self.daily_drawdown_limit
            );
        }
        
        Ok(())
    }
    
    pub fn reset_daily_stats(&mut self) {
        self.daily_pnl = Decimal::ZERO;
        self.daily_volume = Decimal::ZERO;
        self.recent_failures.clear();
    }
}

#[derive(Debug, Clone)]
pub struct RiskValidation {
    pub is_valid: bool,
    pub failures: Vec<String>,
    pub warnings: Vec<String>,
    pub risk_score: f64, // 0-100, lower is better
}

impl RiskValidation {
    pub fn new() -> Self {
        Self {
            is_valid: true,
            failures: Vec::new(),
            warnings: Vec::new(),
            risk_score: 0.0,
        }
    }
    
    pub fn add_failure(&mut self, failure: String) {
        self.failures.push(failure);
        self.is_valid = false;
        self.risk_score += 20.0;
    }
    
    pub fn add_warning(&mut self, warning: String) {
        self.warnings.push(warning);
        self.risk_score += 5.0;
    }
    
    pub fn get_failure_summary(&self) -> String {
        self.failures.join("; ")
    }
    
    pub fn get_warning_summary(&self) -> String {
        self.warnings.join("; ")
    }
}
