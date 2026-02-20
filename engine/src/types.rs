use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ─── Order Book ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub price: Decimal,
    pub size: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OrderBook {
    pub bids: Vec<Order>,
    pub asks: Vec<Order>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Buy,
    Sell,
}

impl OrderBook {
    pub fn best_bid(&self) -> Option<Decimal> {
        self.bids.first().map(|o| o.price)
    }

    pub fn best_ask(&self) -> Option<Decimal> {
        self.asks.first().map(|o| o.price)
    }

    pub fn calculate_vwap(&self, amount: Decimal, side: Side) -> Option<Decimal> {
        let orders = match side {
            Side::Buy => &self.asks,
            Side::Sell => &self.bids,
        };
        let mut remaining = amount;
        let mut total_cost = Decimal::ZERO;
        for order in orders {
            let fill = order.size.min(remaining);
            total_cost += fill * order.price;
            remaining -= fill;
            if remaining.is_zero() {
                break;
            }
        }
        if remaining.is_zero() {
            Some(total_cost / amount)
        } else {
            None
        }
    }

    pub fn total_depth(&self, side: Side) -> Decimal {
        let orders = match side {
            Side::Buy => &self.bids,
            Side::Sell => &self.asks,
        };
        orders.iter().map(|o| o.size).sum()
    }
}

// ─── Market ──────────────────────────────────────────────────────────

/// Market data structure aligned with Polymarket API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Market {
    pub id: String,
    pub condition_id: String,
    pub question: String,
    pub category: String,
    pub volume: Decimal,
    pub outcomes: Vec<String>,
    pub books: Vec<OrderBook>,
    pub end_date: Option<DateTime<Utc>>,
    pub is_neg_risk: bool,
    pub neg_risk_market_id: Option<String>,
    pub resolution_source: Option<String>,
    pub active: bool,
}

impl Market {
    pub fn best_ask(&self, idx: usize) -> Option<Decimal> {
        self.books.get(idx)?.best_ask()
    }
    pub fn best_bid(&self, idx: usize) -> Option<Decimal> {
        self.books.get(idx)?.best_bid()
    }
    pub fn vwap(&self, idx: usize, side: Side, amount: Decimal) -> Option<Decimal> {
        self.books.get(idx)?.calculate_vwap(amount, side)
    }
}

// ─── Opportunities ───────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArbLeg {
    pub outcome_idx: usize,
    pub outcome_name: String,
    pub price: Decimal,
    pub size: Decimal,
    pub side: Side,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArbOpportunity {
    pub id: Uuid,
    pub market_id: String,
    pub market_title: String,
    pub strategy: StrategyType,
    pub details: String,
    pub profit_pct: Decimal,
    pub cost: Decimal,
    pub slippage_pct: Decimal,
    pub liquidity_depth: Decimal,
    pub confidence: Decimal,
    pub timestamp: DateTime<Utc>,
    pub legs: Vec<ArbLeg>,
    pub requires_convert: bool,
    pub bundle_txs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum StrategyType {
    SingleMarketArbitrage,      // YES + NO < 1.00
    CrossConditionalArbitrage, // Related markets arbitrage
    MultiOutcomeArbitrage,     // 3+ outcomes sum < 1
    NegRiskConvert,           // CONVERT mechanism
    HighProbabilityBond,      // 95-99¢ YES or <5¢ NO
    LatencySniping,           // Mempool/order flow reaction
    IntraMarketMispricing,    // Sum ≠ 1, deviation > 4%
    EndStageResolutionTiming, // Near-certain outcomes <24h
    BundleAtomic,             // Multi-leg atomic execution
}

impl std::fmt::Display for StrategyType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SingleMarketArbitrage => write!(f, "Single-Market-Arbitrage"),
            Self::CrossConditionalArbitrage => write!(f, "Cross-Conditional-Arbitrage"),
            Self::MultiOutcomeArbitrage => write!(f, "Multi-Outcome-Arbitrage"),
            Self::NegRiskConvert => write!(f, "NegRisk-CONVERT"),
            Self::HighProbabilityBond => write!(f, "High-Probability-Bond"),
            Self::LatencySniping => write!(f, "Latency-Sniping"),
            Self::IntraMarketMispricing => write!(f, "Intra-Market-Mispricing"),
            Self::EndStageResolutionTiming => write!(f, "End-Stage-Resolution-Timing"),
            Self::BundleAtomic => write!(f, "Bundle-Atomic"),
        }
    }
}

// ─── Execution ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum OrderType {
    FOK,       // Fill-or-Kill
    PostOnly,  // Maker only
    GTC,       // Good-til-Cancel
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionRecord {
    pub id: Uuid,
    pub market_title: String,
    pub strategy: StrategyType,
    pub profit_pct: Decimal,
    pub cost: Decimal,
    pub status: ExecutionStatus,
    pub timestamp: DateTime<Utc>,
    pub tx_hash: String,
    pub latency_ms: u64,
    pub order_type: OrderType,
    pub gas_used: Option<u64>,
    pub bundle_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ExecutionStatus {
    Pending,
    Simulated,
    Submitted,
    Filled,
    PartialFill,
    Cancelled,
    Failed,
    Reverted,
}

impl std::fmt::Display for ExecutionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pending => write!(f, "PENDING"),
            Self::Simulated => write!(f, "SIMULATED"),
            Self::Submitted => write!(f, "SUBMITTED"),
            Self::Filled => write!(f, "FILLED"),
            Self::PartialFill => write!(f, "PARTIAL_FILL"),
            Self::Cancelled => write!(f, "CANCELLED"),
            Self::Failed => write!(f, "FAILED"),
            Self::Reverted => write!(f, "REVERTED"),
        }
    }
}

// ─── Engine Stats ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineStats {
    pub total_profit: Decimal,
    pub win_rate: f64,
    pub avg_latency: f64,
    pub uptime_secs: u64,
    pub total_executions: u64,
    pub total_volume: Decimal,
    pub daily_pnl: Decimal,
    pub daily_drawdown_pct: f64,
    pub max_drawdown_pct: f64,
    pub strategy_counts: std::collections::HashMap<String, u64>,
    pub active_strategies: Vec<String>,
}

impl Default for EngineStats {
    fn default() -> Self {
        Self {
            total_profit: Decimal::ZERO,
            win_rate: 0.0,
            avg_latency: 0.0,
            uptime_secs: 0,
            total_executions: 0,
            total_volume: Decimal::ZERO,
            daily_pnl: Decimal::ZERO,
            daily_drawdown_pct: 0.0,
            max_drawdown_pct: 0.0,
            strategy_counts: std::collections::HashMap::new(),
            active_strategies: vec![
                "Single-Market-Arbitrage".into(),
                "Cross-Conditional-Arbitrage".into(),
                "Multi-Outcome-Arbitrage".into(),
                "NegRisk-CONVERT".into(),
                "High-Probability-Bond".into(),
                "Latency-Sniping".into(),
                "Intra-Market-Mispricing".into(),
                "End-Stage-Resolution-Timing".into(),
                "Bundle-Atomic".into(),
            ],
        }
    }
}

// ─── Engine State ────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineState {
    pub auto_execute: bool,
    pub dry_run: bool,
    pub start_time: DateTime<Utc>,
}

// ─── Sentiment ───────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SentimentSignal {
    pub market_id: String,
    pub source: String,
    pub shift_pct: f64,
    pub direction: String,
    pub timestamp: DateTime<Utc>,
    pub raw_text: String,
}

// ─── Mempool ─────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingTx {
    pub tx_hash: String,
    pub from: String,
    pub to: String,
    pub value_usd: Decimal,
    pub method: String,
    pub market_id: Option<String>,
    pub detected_at: DateTime<Utc>,
}

// ─── Config ──────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub polygon_rpc_url: String,
    pub polygon_ws_url: String,
    pub private_key: String,
    pub polymarket_api_url: String,
    pub polymarket_ws_url: String,
    pub alchemy_url: Option<String>,
    pub neg_risk_adapter_address: String,
    pub clob_exchange_address: String,
    pub max_position_pct: Decimal,
    pub daily_drawdown_limit: f64,
    pub min_liquidity: Decimal,
    pub dry_run: bool,
}

impl EngineConfig {
    pub fn from_env() -> Self {
        Self {
            polygon_rpc_url: std::env::var("POLYGON_RPC_URL")
                .unwrap_or_else(|_| "https://polygon-rpc.com".into()),
            polygon_ws_url: std::env::var("POLYGON_WS_URL")
                .unwrap_or_else(|_| "wss://polygon-bor-rpc.publicnode.com".into()),
            private_key: std::env::var("PRIVATE_KEY")
                .unwrap_or_else(|_| "0x0000000000000000000000000000000000000000000000000000000000000001".into()),
            polymarket_api_url: std::env::var("POLYMARKET_API_URL")
                .unwrap_or_else(|_| "https://gamma-api.polymarket.com".into()),
            polymarket_ws_url: std::env::var("POLYMARKET_WS_URL")
                .unwrap_or_else(|_| "wss://ws-subscriptions-clob.polymarket.com/ws/market".into()),
            alchemy_url: std::env::var("ALCHEMY_URL").ok(),
            neg_risk_adapter_address: std::env::var("NEG_RISK_ADAPTER")
                .unwrap_or_else(|_| "0xC5d563A36AE78145C45a50134d48A1215220f80a".into()),
            clob_exchange_address: std::env::var("CLOB_EXCHANGE")
                .unwrap_or_else(|_| "0x4bFb41d5B3570DeFd03C39a9A4D8dE6Bd8B8982E".into()),
            max_position_pct: dec!(0.03),
            daily_drawdown_limit: 15.0,
            min_liquidity: dec!(5000),
            dry_run: std::env::var("DRY_RUN")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(true),
        }
    }
}

// ─── NegRisk ABI ─────────────────────────────────────────────────────

pub const NEG_RISK_ADAPTER_ABI: &str = r#"[
    {
        "name": "convertPositions",
        "type": "function",
        "inputs": [
            {"name": "marketId", "type": "bytes32"},
            {"name": "indexSets", "type": "uint256[]"},
            {"name": "amount", "type": "uint256"}
        ],
        "outputs": [],
        "stateMutability": "nonpayable"
    },
    {
        "name": "splitPosition",
        "type": "function",
        "inputs": [
            {"name": "marketId", "type": "bytes32"},
            {"name": "amount", "type": "uint256"}
        ],
        "outputs": [],
        "stateMutability": "nonpayable"
    },
    {
        "name": "mergePositions",
        "type": "function",
        "inputs": [
            {"name": "marketId", "type": "bytes32"},
            {"name": "amount", "type": "uint256"}
        ],
        "outputs": [],
        "stateMutability": "nonpayable"
    }
]"#;
