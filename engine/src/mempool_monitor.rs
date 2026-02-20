use crate::types::{PendingTx, Market, SentimentSignal};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use chrono::Utc;
use std::collections::HashMap;
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{info, warn, debug, error};
use anyhow::Result;
use alloy::primitives::{Address, TxHash, Bytes};
use alloy::providers::Provider;
use tokio_tungstenite::{connect_async, tungstenite::Message};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};

pub struct MempoolMonitor {
    pub pending_transactions: Arc<RwLock<HashMap<TxHash, PendingTx>>>,
    pub large_transactions: Arc<RwLock<Vec<PendingTx>>>,
    pub market_transactions: Arc<RwLock<HashMap<String, Vec<PendingTx>>>>,
    pub ws_url: String,
    pub clob_address: Address,
    pub neg_risk_adapter: Address,
    pub threshold_large_tx: Decimal,
    pub max_pending_size: usize,
}

impl MempoolMonitor {
    pub fn new(config: &crate::types::EngineConfig) -> Self {
        Self {
            pending_transactions: Arc::new(RwLock::new(HashMap::new())),
            large_transactions: Arc::new(RwLock::new(Vec::new())),
            market_transactions: Arc::new(RwLock::new(HashMap::new())),
            ws_url: config.polygon_ws_url.clone(),
            clob_address: config.clob_exchange_address.parse().unwrap_or_else(|_| Address::ZERO),
            neg_risk_adapter: config.neg_risk_adapter_address.parse().unwrap_or_else(|_| Address::ZERO),
            threshold_large_tx: dec!(10000), // $10K threshold
            max_pending_size: 10000,
        }
    }
    
    pub async fn start_monitoring(&self) -> Result<()> {
        info!("Starting mempool monitoring on {}", self.ws_url);
        
        // Clone Arcs for the monitoring task
        let pending_txs = self.pending_transactions.clone();
        let large_txs = self.large_transactions.clone();
        let market_txs = self.market_transactions.clone();
        let clob_addr = self.clob_address;
        let neg_risk_addr = self.neg_risk_adapter;
        let threshold = self.threshold_large_tx;
        let ws_url = self.ws_url.clone();
        
        tokio::spawn(async move {
            if let Err(e) = Self::monitor_mempool_websocket(
                pending_txs,
                large_txs,
                market_txs,
                clob_addr,
                neg_risk_addr,
                threshold,
                ws_url,
            ).await {
                error!("Mempool monitoring error: {}", e);
            }
        });
        
        // Start cleanup task
        self.start_cleanup_task().await;
        
        Ok(())
    }
    
    async fn monitor_mempool_websocket(
        pending_txs: Arc<RwLock<HashMap<TxHash, PendingTx>>>,
        large_txs: Arc<RwLock<Vec<PendingTx>>>,
        market_txs: Arc<RwLock<HashMap<String, Vec<PendingTx>>>>,
        clob_address: Address,
        neg_risk_adapter: Address,
        threshold: Decimal,
        ws_url: String,
    ) -> Result<()> {
        let (ws_stream, _) = connect_async(&ws_url).await?;
        let (mut write, mut read) = ws_stream.split();
        
        // Subscribe to pending transactions
        let subscribe_msg = json!({
            "id": 1,
            "method": "eth_subscribe",
            "params": ["newPendingTransactions"]
        });
        
        write.send(Message::Text(subscribe_msg.to_string())).await?;
        
        info!("Subscribed to pending transactions");
        
        while let Some(msg) = read.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Ok(value) = serde_json::from_str::<Value>(&text) {
                        if let Some(tx_hash) = value.get("params")
                            .and_then(|p| p.get("result"))
                            .and_then(|r| r.as_str()) {
                            
                            let hash = tx_hash.parse::<TxHash>().unwrap_or_default();
                            
                            // Process the transaction
                            if let Err(e) = Self::process_pending_transaction(
                                hash,
                                &pending_txs,
                                &large_txs,
                                &market_txs,
                                clob_address,
                                neg_risk_adapter,
                                threshold,
                            ).await {
                                warn!("Error processing transaction {}: {}", hash, e);
                            }
                        }
                    }
                }
                Ok(Message::Binary(_)) => {
                    debug!("Received binary message (unsupported)");
                }
                Ok(Message::Close(_)) => {
                    warn!("WebSocket connection closed");
                    break;
                }
                Err(e) => {
                    error!("WebSocket error: {}", e);
                    break;
                }
            }
        }
        
        Ok(())
    }
    
    async fn process_pending_transaction(
        tx_hash: TxHash,
        pending_txs: &Arc<RwLock<HashMap<TxHash, PendingTx>>>,
        large_txs: &Arc<RwLock<Vec<PendingTx>>>,
        market_txs: &Arc<RwLock<HashMap<String, Vec<PendingTx>>>>,
        clob_address: Address,
        neg_risk_adapter: Address,
        threshold: Decimal,
    ) -> Result<()> {
        // In a real implementation, you would fetch the full transaction details
        // For now, we'll simulate transaction analysis
        
        let simulated_tx = Self::simulate_transaction_analysis(tx_hash, clob_address, neg_risk_adapter).await?;
        
        // Store in pending transactions
        {
            let mut pending = pending_txs.write().await;
            pending.insert(tx_hash, simulated_tx.clone());
            
            // Limit size
            if pending.len() > 10000 {
                let oldest_key = *pending.keys().next().unwrap();
                pending.remove(&oldest_key);
            }
        }
        
        // Check if it's a large transaction
        if simulated_tx.value_usd >= threshold {
            let mut large = large_txs.write().await;
            large.push(simulated_tx.clone());
            
            // Keep only recent large transactions
            large.retain(|tx| (Utc::now() - tx.detected_at).num_seconds() < 300); // 5 minutes
        }
        
        // Store by market if applicable
        if let Some(ref market_id) = simulated_tx.market_id {
            let mut markets = market_txs.write().await;
            let market_tx_list = markets.entry(market_id.clone()).or_insert_with(Vec::new);
            market_tx_list.push(simulated_tx.clone());
            
            // Keep only recent transactions per market
            market_tx_list.retain(|tx| (Utc::now() - tx.detected_at).num_seconds() < 600); // 10 minutes
        }
        
        Ok(())
    }
    
    async fn simulate_transaction_analysis(
        tx_hash: TxHash,
        clob_address: Address,
        neg_risk_adapter: Address,
    ) -> Result<PendingTx> {
        // Simulate transaction analysis
        // In production, this would decode the actual transaction
        
        let is_clob_tx = rand::random::<f64>() < 0.3; // 30% chance it's CLOB-related
        let is_convert_tx = rand::random::<f64>() < 0.1; // 10% chance it's CONVERT
        
        let (method, market_id, value_usd) = if is_clob_tx {
            let method = if rand::random::<bool>() { "buyShares" } else { "sellShares" };
            let value = dec!(5000) + Decimal::from(rand::random::<u64>() % 50000); // $5K-$55K
            let market_id = if rand::random::<f64>() < 0.7 {
                Some(format!("market_{}", rand::random::<u32>()))
            } else {
                None
            };
            (method, market_id, value)
        } else if is_convert_tx {
            ("convertPositions", Some(format!("negrisk_{}", rand::random::<u32>()())), dec!(15000))
        } else {
            ("transfer", None, dec!(1000) + Decimal::from(rand::random::<u64>() % 10000))
        };
        
        Ok(PendingTx {
            tx_hash: format!("{:x}", tx_hash),
            from: format!("0x{:040x}", rand::random::<u64>()),
            to: if is_clob_tx { format!("{:x}", clob_address) } 
                else if is_convert_tx { format!("{:x}", neg_risk_adapter) }
                else { format!("0x{:040x}", rand::random::<u64>()) },
            value_usd,
            method: method.to_string(),
            market_id,
            detected_at: Utc::now(),
        })
    }
    
    async fn start_cleanup_task(&self) {
        let pending_txs = self.pending_transactions.clone();
        let large_txs = self.large_transactions.clone();
        let market_txs = self.market_transactions.clone();
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_secs(30));
            
            loop {
                interval.tick().await;
                
                // Clean up old pending transactions
                {
                    let mut pending = pending_txs.write().await;
                    let cutoff = Utc::now() - chrono::Duration::seconds(60);
                    pending.retain(|_, tx| tx.detected_at > cutoff);
                }
                
                // Clean up old large transactions
                {
                    let mut large = large_txs.write().await;
                    large.retain(|tx| (Utc::now() - tx.detected_at).num_seconds() < 300);
                }
                
                // Clean up old market transactions
                {
                    let mut markets = market_txs.write().await;
                    for (_, tx_list) in markets.iter_mut() {
                        tx_list.retain(|tx| (Utc::now() - tx.detected_at).num_seconds() < 600);
                    }
                }
                
                debug!("Mempool cleanup completed");
            }
        });
    }
    
    pub async fn get_recent_large_transactions(&self, limit: usize) -> Vec<PendingTx> {
        let large = self.large_transactions.read().await;
        large.iter()
            .take(limit)
            .cloned()
            .collect()
    }
    
    pub async fn get_market_transactions(&self, market_id: &str) -> Vec<PendingTx> {
        let markets = self.market_transactions.read().await;
        markets.get(market_id)
            .map(|txs| txs.clone())
            .unwrap_or_default()
    }
    
    pub async fn get_pending_transaction_count(&self) -> usize {
        let pending = self.pending_transactions.read().await;
        pending.len()
    }
    
    pub async fn analyze_mempool_congestion(&self) -> MempoolStats {
        let pending = self.pending_transactions.read().await;
        let large = self.large_transactions.read().await;
        
        let total_pending = pending.len();
        let large_count = large.len();
        
        let total_value: Decimal = pending.values()
            .map(|tx| tx.value_usd)
            .sum();
            
        let avg_gas_price = self.estimate_average_gas_price().await;
        
        MempoolStats {
            total_pending,
            large_transactions: large_count,
            total_value_usd: total_value,
            average_gas_price: avg_gas_price,
            congestion_level: self.calculate_congestion_level(total_pending, total_value),
            last_updated: Utc::now(),
        }
    }
    
    async fn estimate_average_gas_price(&self) -> f64 {
        // In production, this would analyze actual gas prices from pending transactions
        // For now, return a simulated value
        30.0 + (rand::random::<f64>() * 50.0) // 30-80 gwei
    }
    
    fn calculate_congestion_level(&self, pending_count: usize, total_value: Decimal) -> CongestionLevel {
        if pending_count > 5000 || total_value > dec!(1000000) {
            CongestionLevel::High
        } else if pending_count > 2000 || total_value > dec!(500000) {
            CongestionLevel::Medium
        } else {
            CongestionLevel::Low
        }
    }
}

#[derive(Debug, Clone)]
pub struct MempoolStats {
    pub total_pending: usize,
    pub large_transactions: usize,
    pub total_value_usd: Decimal,
    pub average_gas_price: f64,
    pub congestion_level: CongestionLevel,
    pub last_updated: chrono::DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CongestionLevel {
    Low,
    Medium,
    High,
}

impl std::fmt::Display for CongestionLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Low => write!(f, "LOW"),
            Self::Medium => write!(f, "MEDIUM"),
            Self::High => write!(f, "HIGH"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::EngineConfig;
    
    #[test]
    fn test_mempool_monitor_creation() {
        let config = EngineConfig::from_env();
        let monitor = MempoolMonitor::new(&config);
        
        assert_eq!(monitor.threshold_large_tx, dec!(10000));
        assert_eq!(monitor.max_pending_size, 10000);
    }
    
    #[tokio::test]
    async fn test_transaction_simulation() {
        let tx_hash = alloy::primitives::TxHash::from_slice(&[1u8; 32]);
        let clob_addr = Address::ZERO;
        let neg_risk_addr = Address::ZERO;
        
        let tx = MempoolMonitor::simulate_transaction_analysis(
            tx_hash, clob_addr, neg_risk_addr
        ).await.unwrap();
        
        assert!(!tx.tx_hash.is_empty());
        assert!(!tx.from.is_empty());
        assert!(!tx.to.is_empty());
        assert!(tx.value_usd > dec!(0));
    }
}
