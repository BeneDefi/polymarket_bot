use crate::types::{Market, ArbOpportunity, StrategyType, ExecutionRecord, ExecutionStatus, OrderBook, Order, Side};
use crate::strategies::StrategyManager;
use crate::risk::RiskEngine;
use crate::executor::Executor;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::{Utc, DateTime, Duration};
use std::collections::HashMap;
use serde::{Serialize, Deserialize};
use uuid::Uuid;
use tracing::{info, warn, debug, error};
use anyhow::Result;

pub struct BacktestEngine {
    pub config: BacktestConfig,
    pub market_data: MarketDataLoader,
    pub results: BacktestResults,
    pub current_time: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct BacktestConfig {
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    pub initial_capital: Decimal,
    pub commission_rate: Decimal,
    pub slippage_model: SlippageModel,
    pub latency_model: LatencyModel,
    pub strategies: Vec<StrategyType>,
    pub risk_parameters: RiskParameters,
    pub execution_mode: ExecutionMode,
}

#[derive(Debug, Clone)]
pub enum SlippageModel {
    Fixed(Decimal), // Fixed percentage slippage
    Linear(Decimal), // Linear based on trade size
    VolumeBased, // Based on market depth
    None, // No slippage
}

#[derive(Debug, Clone)]
pub enum LatencyModel {
    Fixed(u64), // Fixed latency in ms
    Normal(u64, u64), // Mean and std dev
    StrategyBased(HashMap<StrategyType, u64>), // Different latency per strategy
    None, // No latency
}

#[derive(Debug, Clone)]
pub struct RiskParameters {
    pub max_position_size: Decimal,
    pub max_daily_loss: Decimal,
    pub max_drawdown: Decimal,
    pub min_liquidity: Decimal,
    pub max_slippage: Decimal,
}

#[derive(Debug, Clone)]
pub enum ExecutionMode {
    Simulated,
    Realistic,
    Conservative,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResults {
    pub start_date: DateTime<Utc>,
    pub end_date: DateTime<Utc>,
    pub initial_capital: Decimal,
    pub final_capital: Decimal,
    pub total_return: Decimal,
    pub total_return_pct: f64,
    pub annualized_return: f64,
    pub sharpe_ratio: f64,
    pub max_drawdown: Decimal,
    pub max_drawdown_pct: f64,
    pub win_rate: f64,
    pub profit_factor: f64,
    pub total_trades: u64,
    pub winning_trades: u64,
    pub losing_trades: u64,
    pub average_win: Decimal,
    pub average_loss: Decimal,
    pub largest_win: Decimal,
    pub largest_loss: Decimal,
    pub average_trade_duration: Duration,
    pub strategy_results: HashMap<StrategyType, StrategyResults>,
    pub monthly_returns: Vec<MonthlyReturn>,
    pub daily_returns: Vec<DailyReturn>,
    pub equity_curve: Vec<EquityPoint>,
    pub trade_log: Vec<TradeRecord>,
    pub risk_metrics: RiskMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyResults {
    pub strategy: StrategyType,
    pub total_trades: u64,
    pub winning_trades: u64,
    pub losing_trades: u64,
    pub win_rate: f64,
    pub total_profit: Decimal,
    pub total_loss: Decimal,
    pub net_profit: Decimal,
    pub profit_factor: f64,
    pub average_trade: Decimal,
    pub average_win: Decimal,
    pub average_loss: Decimal,
    pub largest_win: Decimal,
    pub largest_loss: Decimal,
    pub max_consecutive_wins: u32,
    pub max_consecutive_losses: u32,
    pub average_latency: f64,
    pub sharpe_ratio: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyReturn {
    pub month: String,
    pub return_pct: f64,
    pub profit: Decimal,
    pub trades: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyReturn {
    pub date: String,
    pub return_pct: f64,
    pub equity: Decimal,
    pub trades: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EquityPoint {
    pub timestamp: DateTime<Utc>,
    pub equity: Decimal,
    pub cash: Decimal,
    pub positions_value: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeRecord {
    pub id: Uuid,
    pub timestamp: DateTime<Utc>,
    pub strategy: StrategyType,
    pub market_id: String,
    pub market_title: String,
    pub entry_price: Decimal,
    pub exit_price: Option<Decimal>,
    pub quantity: Decimal,
    pub profit: Option<Decimal>,
    pub profit_pct: Option<f64>,
    pub status: TradeStatus,
    pub entry_latency: u64,
    pub exit_latency: Option<u64>,
    pub commission: Decimal,
    pub slippage: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TradeStatus {
    Open,
    Closed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskMetrics {
    pub var_95: Decimal, // Value at Risk (95% confidence)
    pub var_99: Decimal, // Value at Risk (99% confidence)
    pub cvar_95: Decimal, // Conditional Value at Risk (95%)
    pub beta: f64, // Market beta
    pub alpha: f64, // Alpha
    pub information_ratio: f64,
    pub sortino_ratio: f64,
    pub calmar_ratio: f64,
    pub max_consecutive_losses: u32,
    pub recovery_factor: f64,
}

pub struct MarketDataLoader {
    markets: HashMap<String, Vec<MarketSnapshot>>,
}

#[derive(Debug, Clone)]
pub struct MarketSnapshot {
    pub timestamp: DateTime<Utc>,
    pub market_id: String,
    pub books: Vec<OrderBook>,
    pub volume: Decimal,
    pub price_changes: Vec<Decimal>,
}

impl BacktestEngine {
    pub fn new(config: BacktestConfig) -> Self {
        Self {
            config: config.clone(),
            market_data: MarketDataLoader::new(),
            results: BacktestResults::new(config.start_date, config.end_date, config.initial_capital),
            current_time: config.start_date,
        }
    }
    
    pub async fn run_backtest(&mut self) -> Result<BacktestResults> {
        info!("Starting backtest from {} to {}", self.config.start_date, self.config.end_date);
        
        // Load market data
        self.load_market_data().await?;
        
        // Initialize components
        let risk_engine = RiskEngine::new();
        let executor = Executor::new(crate::types::EngineConfig::from_env());
        
        // Run backtest loop
        self.run_backtest_loop(&risk_engine, &executor).await?;
        
        // Calculate final results
        self.calculate_final_results().await?;
        
        info!("Backtest completed. Total return: {:.2}%", self.results.total_return_pct);
        
        Ok(self.results.clone())
    }
    
    async fn load_market_data(&mut self) -> Result<()> {
        info!("Loading market data for backtest period");
        
        // In production, this would load real historical data
        // For now, generate synthetic market data
        self.market_data.generate_synthetic_data(
            &self.config.start_date,
            &self.config.end_date,
            &self.config.strategies,
        ).await?;
        
        Ok(())
    }
    
    async fn run_backtest_loop(
        &mut self,
        risk_engine: &RiskEngine,
        executor: &Executor,
    ) -> Result<()> {
        let mut current_equity = self.config.initial_capital;
        let mut open_positions: Vec<TradeRecord> = Vec::new();
        let mut daily_equity_points = Vec::new();
        
        // Process each time step
        while self.current_time <= self.config.end_date {
            // Get market data for current time
            let current_markets = self.get_markets_at_time(self.current_time).await?;
            
            // Scan for opportunities
            let mut opportunities = Vec::new();
            for market in &current_markets {
                let market_opps = StrategyManager::scan_market(market, &[], &[]);
                opportunities.extend(market_opps);
            }
            
            // Validate opportunities
            let mut valid_opportunities = Vec::new();
            for opp in opportunities {
                if let Ok(market) = self.find_market_by_id(&opp.market_id, &current_markets) {
                    if let Ok(_validation) = risk_engine.validate_opportunity(&opp, market) {
                        valid_opportunities.push(opp);
                    }
                }
            }
            
            // Execute trades
            for opp in valid_opportunities {
                if let Some(trade) = self.execute_trade(&opp, &mut current_equity).await? {
                    open_positions.push(trade);
                }
            }
            
            // Check and close positions
            self.check_and_close_positions(&mut open_positions, &current_markets, &mut current_equity).await?;
            
            // Record equity point
            let positions_value = self.calculate_positions_value(&open_positions, &current_markets).await?;
            daily_equity_points.push(EquityPoint {
                timestamp: self.current_time,
                equity: current_equity + positions_value,
                cash: current_equity,
                positions_value,
            });
            
            // Move to next time step
            self.current_time += Duration::minutes(5); // 5-minute intervals
        }
        
        // Close any remaining positions
        self.close_all_positions(&mut open_positions, &mut current_equity).await?;
        
        // Store equity curve
        self.results.equity_curve = daily_equity_points;
        
        Ok(())
    }
    
    async fn get_markets_at_time(&self, timestamp: DateTime<Utc>) -> Result<Vec<Market>> {
        let mut markets = Vec::new();
        
        for (market_id, snapshots) in &self.market_data.markets {
            if let Some(snapshot) = snapshots.iter().find(|s| s.timestamp == timestamp) {
                let market = Market {
                    id: market_id.clone(),
                    condition_id: format!("0x{}", market_id),
                    question: format!("Market {}", market_id),
                    category: "Test".to_string(),
                    volume: snapshot.volume,
                    outcomes: (0..snapshot.books.len()).map(|i| format!("Outcome {}", i)).collect(),
                    books: snapshot.books.clone(),
                    end_date: Some(timestamp + Duration::hours(24)),
                    is_neg_risk: market_id.contains("negrisk"),
                    neg_risk_market_id: None,
                    resolution_source: None,
                    active: true,
                };
                markets.push(market);
            }
        }
        
        Ok(markets)
    }
    
    fn find_market_by_id<'a>(&self, market_id: &str, markets: &'a [Market]) -> Option<&'a Market> {
        markets.iter().find(|m| m.id == market_id)
    }
    
    async fn execute_trade(
        &mut self,
        opportunity: &ArbOpportunity,
        current_equity: &mut Decimal,
    ) -> Result<Option<TradeRecord>> {
        // Check if we have enough capital
        if opportunity.cost > *current_equity {
            return Ok(None);
        }
        
        // Calculate execution latency
        let latency = self.calculate_execution_latency(&opportunity.strategy).await;
        
        // Calculate slippage and commission
        let slippage = self.calculate_slippage(opportunity).await;
        let commission = opportunity.cost * self.config.commission_rate;
        
        // Create trade record
        let trade = TradeRecord {
            id: Uuid::new_v4(),
            timestamp: self.current_time,
            strategy: opportunity.strategy.clone(),
            market_id: opportunity.market_id.clone(),
            market_title: opportunity.market_title.clone(),
            entry_price: opportunity.cost / opportunity.legs.iter().map(|l| l.size).sum::<Decimal>(),
            exit_price: None,
            quantity: opportunity.legs.iter().map(|l| l.size).sum::<Decimal>(),
            profit: None,
            profit_pct: None,
            status: TradeStatus::Open,
            entry_latency: latency,
            exit_latency: None,
            commission,
            slippage,
        };
        
        // Update capital
        *current_equity -= opportunity.cost + commission + slippage;
        
        Ok(Some(trade))
    }
    
    async fn check_and_close_positions(
        &mut self,
        open_positions: &mut Vec<TradeRecord>,
        current_markets: &[Market],
        current_equity: &mut Decimal,
    ) -> Result<()> {
        let mut positions_to_close = Vec::new();
        
        for (i, trade) in open_positions.iter_mut().enumerate() {
            // Check if position should be closed
            if self.should_close_position(trade, current_markets).await? {
                positions_to_close.push(i);
            }
        }
        
        // Close positions (reverse order to maintain indices)
        for &i in positions_to_close.iter().rev() {
            if let Some(mut trade) = open_positions.remove(i) {
                self.close_position(&mut trade, current_equity).await?;
                self.results.trade_log.push(trade);
            }
        }
        
        Ok(())
    }
    
    async fn should_close_position(&self, trade: &TradeRecord, markets: &[Market]) -> Result<bool> {
        // Simple closing logic: close after 1 hour or at market end
        let time_held = self.current_time - trade.timestamp;
        
        if time_held > Duration::hours(1) {
            return Ok(true);
        }
        
        // Check if market is resolving
        if let Some(market) = markets.iter().find(|m| m.id == trade.market_id) {
            if let Some(end_date) = market.end_date {
                if self.current_time >= end_date - Duration::minutes(30) {
                    return Ok(true);
                }
            }
        }
        
        Ok(false)
    }
    
    async fn close_position(&mut self, trade: &mut TradeRecord, current_equity: &mut Decimal) -> Result<()> {
        // Calculate exit price and profit
        let exit_latency = self.calculate_execution_latency(&trade.strategy).await;
        let exit_slippage = self.calculate_slippage_for_size(trade.quantity).await;
        let exit_commission = trade.quantity * self.config.commission_rate;
        
        // Simulate exit price (in production, would use actual market data)
        let price_change = Decimal::from(rand::random::<f64>() * 0.1 - 0.05); // ±5%
        let exit_price = trade.entry_price * (dec!(1) + price_change);
        
        let gross_proceeds = trade.quantity * exit_price;
        let net_proceeds = gross_proceeds - exit_commission - exit_slippage;
        
        let profit = net_proceeds - (trade.quantity * trade.entry_price);
        let profit_pct = (profit / (trade.quantity * trade.entry_price) * dec!(100)).to_string().parse::<f64>().unwrap_or(0.0);
        
        // Update trade
        trade.exit_price = Some(exit_price);
        trade.profit = Some(profit);
        trade.profit_pct = Some(profit_pct);
        trade.status = if profit > Decimal::ZERO { TradeStatus::Closed } else { TradeStatus::Closed };
        trade.exit_latency = Some(exit_latency);
        
        // Update capital
        *current_equity += net_proceeds;
        
        Ok(())
    }
    
    async fn close_all_positions(&mut self, open_positions: &mut Vec<TradeRecord>, current_equity: &mut Decimal) -> Result<()> {
        for mut trade in open_positions.drain(..) {
            self.close_position(&mut trade, current_equity).await?;
            self.results.trade_log.push(trade);
        }
        
        Ok(())
    }
    
    async fn calculate_positions_value(&self, positions: &[TradeRecord], _markets: &[Market]) -> Result<Decimal> {
        let mut total_value = dec!(0);
        
        for position in positions {
            if position.exit_price.is_some() {
                total_value += position.quantity * position.exit_price.unwrap();
            } else {
                // For open positions, use entry price (simplified)
                total_value += position.quantity * position.entry_price;
            }
        }
        
        Ok(total_value)
    }
    
    async fn calculate_execution_latency(&self, strategy: &StrategyType) -> u64 {
        match &self.config.latency_model {
            LatencyModel::Fixed(latency) => *latency,
            LatencyModel::Normal(mean, std_dev) => {
                let normal_latency = *mean + (rand::random::<f64>() * *std_dev as f64 - *std_dev as f64 / 2.0) as u64;
                normal_latency.max(0)
            }
            LatencyModel::StrategyBased(latencies) => {
                *latencies.get(strategy).unwrap_or(&50)
            }
            LatencyModel::None => 0,
        }
    }
    
    async fn calculate_slippage(&self, opportunity: &ArbOpportunity) -> Decimal {
        match &self.config.slippage_model {
            SlippageModel::Fixed(rate) => opportunity.cost * rate,
            SlippageModel::Linear(rate) => opportunity.cost * rate * opportunity.cost / dec!(10000),
            SlippageModel::VolumeBased => {
                // Higher slippage for larger trades
                opportunity.cost * dec!(0.001) * (opportunity.cost / dec!(1000))
            }
            SlippageModel::None => Decimal::ZERO,
        }
    }
    
    async fn calculate_slippage_for_size(&self, size: Decimal) -> Decimal {
        match &self.config.slippage_model {
            SlippageModel::Fixed(rate) => size * rate,
            SlippageModel::Linear(rate) => size * rate * size / dec!(10000),
            SlippageModel::VolumeBased => size * dec!(0.001) * (size / dec!(1000)),
            SlippageModel::None => Decimal::ZERO,
        }
    }
    
    async fn calculate_final_results(&mut self) -> Result<()> {
        let trades = &self.results.trade_log;
        
        // Basic metrics
        self.results.total_trades = trades.len() as u64;
        self.results.winning_trades = trades.iter().filter(|t| t.profit.unwrap_or(Decimal::ZERO) > Decimal::ZERO).count() as u64;
        self.results.losing_trades = trades.iter().filter(|t| t.profit.unwrap_or(Decimal::ZERO) < Decimal::ZERO).count() as u64;
        
        if self.results.total_trades > 0 {
            self.results.win_rate = self.results.winning_trades as f64 / self.results.total_trades as f64;
        }
        
        // Profit metrics
        let total_profit: Decimal = trades.iter()
            .filter_map(|t| t.profit)
            .filter(|p| *p > Decimal::ZERO)
            .sum();
            
        let total_loss: Decimal = trades.iter()
            .filter_map(|t| t.profit)
            .filter(|p| *p < Decimal::ZERO)
            .map(|p| p.abs())
            .sum();
        
        self.results.total_profit = total_profit - total_loss;
        self.results.final_capital = self.config.initial_capital + self.results.total_profit;
        self.results.total_return = self.results.final_capital - self.config.initial_capital;
        self.results.total_return_pct = (self.results.total_return / self.config.initial_capital * dec!(100)).to_string().parse::<f64>().unwrap_or(0.0);
        
        // Calculate annualized return
        let days = (self.config.end_date - self.config.start_date).num_days() as f64;
        if days > 0.0 {
            let daily_return = (self.results.final_capital / self.config.initial_capital).to_string().parse::<f64>().unwrap_or(1.0);
            self.results.annualized_return = (daily_return.powf(365.0 / days) - 1.0) * 100.0;
        }
        
        // Calculate strategy-specific results
        self.calculate_strategy_results().await?;
        
        // Calculate risk metrics
        self.calculate_risk_metrics().await?;
        
        // Calculate equity curve metrics
        self.calculate_equity_metrics().await?;
        
        Ok(())
    }
    
    async fn calculate_strategy_results(&mut self) -> Result<()> {
        let mut strategy_groups: HashMap<StrategyType, Vec<&TradeRecord>> = HashMap::new();
        
        for trade in &self.results.trade_log {
            strategy_groups.entry(trade.strategy.clone()).or_insert_with(Vec::new).push(trade);
        }
        
        for (strategy, trades) in strategy_groups {
            let total_trades = trades.len() as u64;
            let winning_trades = trades.iter().filter(|t| t.profit.unwrap_or(Decimal::ZERO) > Decimal::ZERO).count() as u64;
            let losing_trades = trades.iter().filter(|t| t.profit.unwrap_or(Decimal::ZERO) < Decimal::ZERO).count() as u64;
            
            let win_rate = if total_trades > 0 { winning_trades as f64 / total_trades as f64 } else { 0.0 };
            
            let strategy_profit: Decimal = trades.iter().filter_map(|t| t.profit).sum();
            let strategy_loss: Decimal = trades.iter().filter_map(|t| t.profit).filter(|p| *p < Decimal::ZERO).map(|p| p.abs()).sum();
            
            let profit_factor = if strategy_loss > Decimal::ZERO {
                (strategy_profit / strategy_loss).to_string().parse::<f64>().unwrap_or(0.0)
            } else {
                f64::INFINITY
            };
            
            let results = StrategyResults {
                strategy: strategy.clone(),
                total_trades,
                winning_trades,
                losing_trades,
                win_rate,
                total_profit: strategy_profit,
                total_loss: strategy_loss,
                net_profit: strategy_profit - strategy_loss,
                profit_factor,
                average_trade: if total_trades > 0 { (strategy_profit - strategy_loss) / Decimal::from(total_trades) } else { Decimal::ZERO },
                average_win: if winning_trades > 0 { strategy_profit / Decimal::from(winning_trades) } else { Decimal::ZERO },
                average_loss: if losing_trades > 0 { strategy_loss / Decimal::from(losing_trades) } else { Decimal::ZERO },
                largest_win: trades.iter().filter_map(|t| t.profit).filter(|p| *p > Decimal::ZERO).max().unwrap_or(Decimal::ZERO),
                largest_loss: trades.iter().filter_map(|t| t.profit).filter(|p| *p < Decimal::ZERO).map(|p| p.abs()).max().unwrap_or(Decimal::ZERO),
                max_consecutive_wins: 0, // TODO: Calculate
                max_consecutive_losses: 0, // TODO: Calculate
                average_latency: 0.0, // TODO: Calculate
                sharpe_ratio: 0.0, // TODO: Calculate
            };
            
            self.results.strategy_results.insert(strategy, results);
        }
        
        Ok(())
    }
    
    async fn calculate_risk_metrics(&mut self) -> Result<()> {
        let returns: Vec<f64> = self.results.daily_returns.iter().map(|r| r.return_pct).collect();
        
        if returns.len() > 1 {
            // Calculate VaR
            let mut sorted_returns = returns.clone();
            sorted_returns.sort_by(|a, b| a.partial_cmp(b).unwrap());
            
            let var_95_index = (sorted_returns.len() as f64 * 0.05) as usize;
            let var_99_index = (sorted_returns.len() as f64 * 0.01) as usize;
            
            if var_95_index < sorted_returns.len() {
                self.results.risk_metrics.var_95 = Decimal::from_str_radix(&sorted_returns[var_95_index].to_string(), 10).unwrap_or_default() / dec!(100);
            }
            if var_99_index < sorted_returns.len() {
                self.results.risk_metrics.var_99 = Decimal::from_str_radix(&sorted_returns[var_99_index].to_string(), 10).unwrap_or_default() / dec!(100);
            }
        }
        
        // Calculate max drawdown from equity curve
        let mut peak = self.config.initial_capital;
        let mut max_drawdown = Decimal::ZERO;
        
        for point in &self.results.equity_curve {
            if point.equity > peak {
                peak = point.equity;
            }
            let drawdown = (peak - point.equity) / peak;
            if drawdown > max_drawdown {
                max_drawdown = drawdown;
            }
        }
        
        self.results.max_drawdown = max_drawdown;
        self.results.max_drawdown_pct = (max_drawdown * dec!(100)).to_string().parse::<f64>().unwrap_or(0.0);
        
        Ok(())
    }
    
    async fn calculate_equity_metrics(&mut self) -> Result<()> {
        // Calculate daily returns from equity curve
        let mut daily_returns = Vec::new();
        let mut previous_equity = self.config.initial_capital;
        
        for point in &self.results.equity_curve {
            if point.equity != previous_equity {
                let return_pct = ((point.equity - previous_equity) / previous_equity * dec!(100)).to_string().parse::<f64>().unwrap_or(0.0);
                daily_returns.push(DailyReturn {
                    date: point.timestamp.format("%Y-%m-%d").to_string(),
                    return_pct,
                    equity: point.equity,
                    trades: 0, // TODO: Count trades for this day
                });
                previous_equity = point.equity;
            }
        }
        
        self.results.daily_returns = daily_returns;
        
        // Calculate Sharpe ratio
        if !self.results.daily_returns.is_empty() {
            let returns: Vec<f64> = self.results.daily_returns.iter().map(|r| r.return_pct).collect();
            let mean_return = returns.iter().sum::<f64>() / returns.len() as f64;
            let variance = returns.iter().map(|r| (r - mean_return).powi(2)).sum::<f64>() / (returns.len() - 1) as f64;
            let std_dev = variance.sqrt();
            
            if std_dev > 0.0 {
                self.results.sharpe_ratio = (mean_return / std_dev) * (365.0_f64).sqrt(); // Annualized
            }
        }
        
        Ok(())
    }
}

impl MarketDataLoader {
    pub fn new() -> Self {
        Self {
            markets: HashMap::new(),
        }
    }
    
    pub async fn generate_synthetic_data(
        &mut self,
        start_date: &DateTime<Utc>,
        end_date: &DateTime<Utc>,
        strategies: &[StrategyType],
    ) -> Result<()> {
        info!("Generating synthetic market data");
        
        // Generate different types of markets for different strategies
        let market_configs = vec![
            ("market_1", 2, false), // Simple 2-outcome market
            ("market_2", 3, false), // 3-outcome market
            ("market_3", 4, false), // 4-outcome market
            ("negrisk_1", 3, true), // NegRisk market
            ("negrisk_2", 5, true), // NegRisk market with 5 outcomes
        ];
        
        for (market_id, outcome_count, is_neg_risk) in market_configs {
            let mut snapshots = Vec::new();
            let mut current_time = *start_date;
            
            while current_time <= *end_date {
                let books = self.generate_order_books(outcome_count, is_neg_risk).await;
                let volume = dec!(10000) + Decimal::from(rand::random::<u64>() % 90000);
                let price_changes = vec![Decimal::from(rand::random::<f64>() * 0.02 - 0.01); outcome_count];
                
                snapshots.push(MarketSnapshot {
                    timestamp: current_time,
                    market_id: market_id.to_string(),
                    books,
                    volume,
                    price_changes,
                });
                
                current_time += Duration::minutes(5);
            }
            
            self.markets.insert(market_id.to_string(), snapshots);
        }
        
        Ok(())
    }
    
    async fn generate_order_books(&self, outcome_count: usize, is_neg_risk: bool) -> Vec<OrderBook> {
        let mut books = Vec::new();
        
        for i in 0..outcome_count {
            let base_price = if is_neg_risk {
                // NegRisk markets have different price dynamics
                0.2 + (i as f64 * 0.15)
            } else {
                // Standard markets
                0.1 + (i as f64 * 0.3)
            };
            
            let spread = 0.01 + rand::random::<f64>() * 0.02;
            
            let mut bids = Vec::new();
            let mut asks = Vec::new();
            
            // Generate order book depth
            for level in 0..10 {
                let bid_price = base_price - (level as f64 + 1.0) * 0.001;
                let ask_price = base_price + spread + (level as f64 + 1.0) * 0.001;
                
                if bid_price > 0.0 {
                    bids.push(Order {
                        price: Decimal::from_str_radix(&bid_price.to_string(), 10).unwrap_or_default(),
                        size: rust_decimal::Decimal::from(1000 + (rand::random::<u64>() % 9000)),
                    });
                }
                
                asks.push(Order {
                    price: Decimal::from_str_radix(&ask_price.to_string(), 10).unwrap_or_default(),
                    size: rust_decimal::Decimal::from(1000 + (rand::random::<u64>() % 9000)),
                });
            }
            
            books.push(OrderBook { bids, asks });
        }
        
        books
    }
}

impl BacktestResults {
    pub fn new(start_date: DateTime<Utc>, end_date: DateTime<Utc>, initial_capital: Decimal) -> Self {
        Self {
            start_date,
            end_date,
            initial_capital,
            final_capital: initial_capital,
            total_return: Decimal::ZERO,
            total_return_pct: 0.0,
            annualized_return: 0.0,
            sharpe_ratio: 0.0,
            max_drawdown: Decimal::ZERO,
            max_drawdown_pct: 0.0,
            win_rate: 0.0,
            profit_factor: 0.0,
            total_trades: 0,
            winning_trades: 0,
            losing_trades: 0,
            average_win: Decimal::ZERO,
            average_loss: Decimal::ZERO,
            largest_win: Decimal::ZERO,
            largest_loss: Decimal::ZERO,
            average_trade_duration: Duration::zero(),
            strategy_results: HashMap::new(),
            monthly_returns: Vec::new(),
            daily_returns: Vec::new(),
            equity_curve: Vec::new(),
            trade_log: Vec::new(),
            risk_metrics: RiskMetrics::default(),
        }
    }
}

impl Default for RiskMetrics {
    fn default() -> Self {
        Self {
            var_95: Decimal::ZERO,
            var_99: Decimal::ZERO,
            cvar_95: Decimal::ZERO,
            beta: 0.0,
            alpha: 0.0,
            information_ratio: 0.0,
            sortino_ratio: 0.0,
            calmar_ratio: 0.0,
            max_consecutive_losses: 0,
            recovery_factor: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_backtest_config() {
        let config = BacktestConfig {
            start_date: Utc::now(),
            end_date: Utc::now() + Duration::days(30),
            initial_capital: dec!(10000),
            commission_rate: dec!(0.001),
            slippage_model: SlippageModel::Fixed(dec!(0.002)),
            latency_model: LatencyModel::Fixed(50),
            strategies: vec![StrategyType::SingleMarketArbitrage],
            risk_parameters: RiskParameters {
                max_position_size: dec!(1000),
                max_daily_loss: dec!(500),
                max_drawdown: dec!(0.1),
                min_liquidity: dec!(5000),
                max_slippage: dec!(0.01),
            },
            execution_mode: ExecutionMode::Simulated,
        };
        
        assert_eq!(config.initial_capital, dec!(10000));
        assert_eq!(config.commission_rate, dec!(0.001));
    }
    
    #[test]
    fn test_market_data_loader() {
        let loader = MarketDataLoader::new();
        assert!(loader.markets.is_empty());
    }
}
