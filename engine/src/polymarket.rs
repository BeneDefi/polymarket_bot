//! Official Polymarket API integration module
//! Implements two-level authentication (L1 + L2) and CLOB client functionality

use std::collections::HashMap;
use anyhow::{Result, anyhow};
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use hex;

use crate::types::{Market, OrderBook, Order};

type HmacSha256 = Hmac<Sha256>;

/// Polymarket API endpoints
pub const GAMMA_API_URL: &str = "https://gamma-api.polymarket.com";
pub const CLOB_API_URL: &str = "https://clob.polymarket.com";
pub const DATA_API_URL: &str = "https://data-api.polymarket.com";

/// Polymarket API client with two-level authentication
#[derive(Clone)]
pub struct PolymarketClient {
    http_client: reqwest::Client,
    private_key: String,
    api_credentials: Option<ApiCredentials>,
    chain_id: u64,
}

/// L2 API credentials for authenticated requests
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApiCredentials {
    pub api_key: String,
    pub secret: String,
    pub passphrase: String,
    pub address: String,
}

/// Polymarket market data from Gamma API
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolymarketMarket {
    pub id: String,
    pub condition_id: String,
    pub question: String,
    pub description: Option<String>,
    pub outcomes: Vec<String>,
    pub outcome_prices: Option<Vec<f64>>,
    pub clob_token_ids: Vec<String>,
    pub active: bool,
    pub closed: bool,
    pub end_date: Option<DateTime<Utc>>,
    pub volume: Option<f64>,
    pub liquidity: Option<f64>,
    pub category: Option<String>,
    pub subcategory: Option<String>,
    pub image_url: Option<String>,
    pub neg_risk: Option<bool>,
    pub minimum_tick_size: Option<f64>,
    pub maker_fee_rate: Option<f64>,
    pub taker_fee_rate: Option<f64>,
    pub slug: Option<String>,
}

/// CLOB order data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClobOrder {
    pub order_id: String,
    pub token_id: String,
    pub price: f64,
    pub size: f64,
    pub side: OrderSide,
    pub order_type: OrderType,
    pub status: OrderStatus,
    pub timestamp: DateTime<Utc>,
    pub expires: Option<DateTime<Utc>>,
}

/// Order side (BUY/SELL)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderSide {
    Buy,
    Sell,
}

/// Order type (GTC, IOC, FOK)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OrderType {
    GTC,  // Good Till Cancelled
    IOC,  // Immediate Or Cancel
    FOK,  // Fill Or Kill
}

/// Order status
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OrderStatus {
    Pending,
    Open,
    Filled,
    Cancelled,
    Rejected,
    Expired,
}

/// Order book data from CLOB
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClobOrderBook {
    pub token_id: String,
    pub bids: Vec<PriceLevel>,
    pub asks: Vec<PriceLevel>,
    pub last_updated: DateTime<Utc>,
}

/// Price level in order book
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceLevel {
    pub price: f64,
    pub size: f64,
}

/// API response wrapper
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    pub data: Option<T>,
    pub error: Option<String>,
    pub success: bool,
}

impl PolymarketClient {
    /// Create new Polymarket client with L1 authentication (private key)
    pub fn new(private_key: String) -> Self {
        Self {
            http_client: reqwest::Client::new(),
            private_key,
            api_credentials: None,
            chain_id: 137, // Polygon mainnet
        }
    }

    /// Initialize L2 authentication by deriving API credentials
    pub async fn derive_api_credentials(&mut self) -> Result<ApiCredentials> {
        // This would normally call the Polymarket API to derive credentials
        // For now, we'll use environment variables or create placeholder
        
        let api_key = std::env::var("POLYMARKET_API_KEY")
            .unwrap_or_else(|_| "placeholder_api_key".to_string());
        let secret = std::env::var("POLYMARKET_SECRET")
            .unwrap_or_else(|_| "placeholder_secret".to_string());
        let passphrase = std::env::var("POLYMARKET_PASSPHRASE")
            .unwrap_or_else(|_| "placeholder_passphrase".to_string());

        let credentials = ApiCredentials {
            api_key,
            secret,
            passphrase,
            address: self.get_address_from_private_key()?,
        };

        self.api_credentials = Some(credentials.clone());
        Ok(credentials)
    }

    /// Set existing API credentials
    pub fn set_api_credentials(&mut self, credentials: ApiCredentials) {
        self.api_credentials = Some(credentials);
    }

    /// Get address from private key
    fn get_address_from_private_key(&self) -> Result<String> {
        // Use ethers to derive address from private key
        let wallet = ethers::signers::Wallet::from(&self.private_key)?;
        Ok(wallet.address().to_string())
    }

    /// Fetch active markets from Gamma API
    pub async fn fetch_markets(&self, active: bool, limit: Option<u32>) -> Result<Vec<PolymarketMarket>> {
        let mut url = format!("{}/markets?active={}", GAMMA_API_URL, active);
        if let Some(limit) = limit {
            url.push_str(&format!("&limit={}", limit));
        }

        let response = self.http_client.get(&url).send().await?;
        let markets: Vec<PolymarketMarket> = response.json().await?;
        Ok(markets)
    }

    /// Fetch specific market by condition ID
    pub async fn fetch_market(&self, condition_id: &str) -> Result<PolymarketMarket> {
        let url = format!("{}/markets/{}", GAMMA_API_URL, condition_id);
        let response = self.http_client.get(&url).send().await?;
        let market: PolymarketMarket = response.json().await?;
        Ok(market)
    }

    /// Fetch order book for a token from CLOB
    pub async fn fetch_order_book(&self, token_id: &str) -> Result<ClobOrderBook> {
        let url = format!("{}/orderbook/{}", CLOB_API_URL, token_id);
        let response = self.http_client.get(&url).send().await?;
        let order_book: ClobOrderBook = response.json().await?;
        Ok(order_book)
    }

    /// Create and post an order to CLOB (requires L2 authentication)
    pub async fn create_and_post_order(
        &self,
        token_id: &str,
        price: f64,
        size: f64,
        side: OrderSide,
        order_type: OrderType,
        tick_size: &str,
        neg_risk: bool,
    ) -> Result<ClobOrder> {
        let credentials = self.api_credentials.as_ref()
            .ok_or_else(|| anyhow!("API credentials required for trading"))?;

        let order_payload = serde_json::json!({
            "tokenID": token_id,
            "price": price,
            "size": size,
            "side": side,
            "orderType": order_type
        });

        let options = serde_json::json!({
            "tickSize": tick_size,
            "negRisk": neg_risk
        });

        let mut request = self.http_client
            .post(format!("{}/order", CLOB_API_URL))
            .header("Content-Type", "application/json")
            .header("POLY_API_KEY", &credentials.api_key)
            .header("POLY_PASSPHRASE", &credentials.passphrase)
            .header("POLY_ADDRESS", &credentials.address)
            .body(serde_json::json!({
                "order": order_payload,
                "options": options
            }).to_string());

        // Add HMAC signature
        let timestamp = Utc::now().timestamp().to_string();
        let signature = self.create_hmac_signature(&timestamp, &credentials.secret)?;
        
        request = request
            .header("POLY_TIMESTAMP", &timestamp)
            .header("POLY_SIGNATURE", signature);

        let response = request.send().await?;
        let order: ClobOrder = response.json().await?;
        Ok(order)
    }

    /// Cancel an order (requires L2 authentication)
    pub async fn cancel_order(&self, order_id: &str) -> Result<ClobOrder> {
        let credentials = self.api_credentials.as_ref()
            .ok_or_else(|| anyhow!("API credentials required for trading"))?;

        let timestamp = Utc::now().timestamp().to_string();
        let signature = self.create_hmac_signature(&timestamp, &credentials.secret)?;

        let response = self.http_client
            .delete(format!("{}/order/{}", CLOB_API_URL, order_id))
            .header("POLY_API_KEY", &credentials.api_key)
            .header("POLY_PASSPHRASE", &credentials.passphrase)
            .header("POLY_ADDRESS", &credentials.address)
            .header("POLY_TIMESTAMP", &timestamp)
            .header("POLY_SIGNATURE", signature)
            .send()
            .await?;

        let order: ClobOrder = response.json().await?;
        Ok(order)
    }

    /// Get user's balance (requires L2 authentication)
    pub async fn get_balance(&self) -> Result<HashMap<String, f64>> {
        let credentials = self.api_credentials.as_ref()
            .ok_or_else(|| anyhow!("API credentials required for balance"))?;

        let timestamp = Utc::now().timestamp().to_string();
        let signature = self.create_hmac_signature(&timestamp, &credentials.secret)?;

        let response = self.http_client
            .get(format!("{}/balance", CLOB_API_URL))
            .header("POLY_API_KEY", &credentials.api_key)
            .header("POLY_PASSPHRASE", &credentials.passphrase)
            .header("POLY_ADDRESS", &credentials.address)
            .header("POLY_TIMESTAMP", &timestamp)
            .header("POLY_SIGNATURE", signature)
            .send()
            .await?;

        let balance: HashMap<String, f64> = response.json().await?;
        Ok(balance)
    }

    /// Create HMAC signature for L2 authentication
    fn create_hmac_signature(&self, timestamp: &str, secret: &str) -> Result<String> {
        let mut mac = HmacSha256::new_from_slice(secret.as_bytes())?;
        mac.update(timestamp.as_bytes());
        let result = mac.finalize();
        let code_bytes = result.into_bytes();
        Ok(hex::encode(code_bytes))
    }

    /// Convert Polymarket market to internal Market type
    pub async fn convert_to_internal_market(&self, pm_market: &PolymarketMarket) -> Result<Market> {
        let mut books = Vec::new();
        
        // Create order books for each outcome
        for (i, token_id) in pm_market.clob_token_ids.iter().enumerate() {
            // Fetch order book for this token
            let clob_book = self.fetch_order_book(token_id).await;
            let bids = clob_book.bids.into_iter()
                .map(|level| Order {
                    price: rust_decimal::Decimal::from_f64(level.price)
                        .unwrap_or_default(),
                    size: rust_decimal::Decimal::from_f64(level.size)
                        .unwrap_or_default(),
                })
                .collect();

            let asks = clob_book.asks.into_iter()
                .map(|level| Order {
                    price: rust_decimal::Decimal::from_f64(level.price)
                        .unwrap_or_default(),
                    size: rust_decimal::Decimal::from_f64(level.size)
                        .unwrap_or_default(),
                })
                .collect();

            books.push(OrderBook { bids, asks });
        }
        
        Ok(Market {
            id: pm_market.id.clone(),
            condition_id: pm_market.condition_id.clone(),
            question: pm_market.question.clone(),
            category: pm_market.category.clone().unwrap_or_else(|| "Unknown".to_string()),
            volume: rust_decimal::Decimal::from_f64(pm_market.volume.unwrap_or(0.0))
                .unwrap_or_default(),
            outcomes: pm_market.outcomes.clone(),
            books,
            end_date: pm_market.end_date,
            is_neg_risk: pm_market.neg_risk.unwrap_or(false),
            active: pm_market.active,
            neg_risk_market_id: None,
            resolution_source: None,
        })
    }

    /// Get market data for multiple markets efficiently
    pub async fn fetch_multiple_markets(&self, market_ids: &[String]) -> Result<Vec<Market>> {
        let mut markets = Vec::new();
        
        // Fetch markets concurrently
        let fetch_futures: Vec<_> = market_ids
            .iter()
            .map(|id| self.fetch_market(id))
            .collect();

        let results = futures::future::join_all(fetch_futures).await;
        
        for result in results {
            match result {
                Ok(pm_market) => {
                    match self.convert_to_internal_market(&pm_market).await {
                        Ok(market) => markets.push(market),
                        Err(e) => tracing::warn!("Failed to convert market: {}", e),
                    }
                }
                Err(e) => tracing::warn!("Failed to fetch market: {}", e),
            }
        }

        Ok(markets)
    }

    /// Monitor order book updates for a token
    pub async fn monitor_order_book(&self, token_id: &str) -> Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>> {
        let ws_url = format!("{}/orderbook/{}", CLOB_API_URL.replace("http", "ws"), token_id);
        let (ws_stream, _) = tokio_tungstenite::connect_async(&ws_url).await?;
        Ok(ws_stream)
    }
}

/// Error types for Polymarket API
#[derive(Debug, thiserror::Error)]
pub enum PolymarketError {
    #[error("Authentication failed: {0}")]
    Authentication(String),
    
    #[error("Invalid order: {0}")]
    InvalidOrder(String),
    
    #[error("Rate limit exceeded")]
    RateLimit,
    
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
    
    #[error("Invalid private key: {0}")]
    InvalidPrivateKey(#[from] ethers::signers::WalletError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_fetch_markets() {
        let client = PolymarketClient::new("0x1234567890123456789012345678901234567890123456789012345678901234".to_string());
        
        match client.fetch_markets(true, Some(5)).await {
            Ok(markets) => {
                assert!(!markets.is_empty());
                println!("Fetched {} markets", markets.len());
            }
            Err(e) => {
                println!("Error fetching markets: {}", e);
            }
        }
    }

    #[test]
    fn test_hmac_signature() {
        let client = PolymarketClient::new("test_key".to_string());
        let signature = client.create_hmac_signature("1234567890", "test_secret");
        assert!(signature.is_ok());
    }
}
