use crate::types::{Market, OrderBook, Order, EngineConfig};
use dashmap::DashMap;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, warn, error, debug};
use chrono::Utc;
use serde::Deserialize;

pub struct MarketManager {
    pub markets: Arc<DashMap<String, Market>>,
    config: EngineConfig,
    http_client: reqwest::Client,
    ws_connected: Arc<Mutex<bool>>,
}

#[derive(Debug, Deserialize)]
struct GammaMarket {
    #[serde(rename = "conditionId")]
    condition_id: Option<String>,
    question: Option<String>,
    slug: Option<String>,
    category: Option<String>,
    volume: Option<f64>,
    outcomes: Option<Vec<String>>,
    #[serde(rename = "endDate")]
    end_date: Option<String>,
    active: Option<bool>,
    #[serde(rename = "negRisk")]
    neg_risk: Option<bool>,
    #[serde(rename = "negRiskMarketId")]
    neg_risk_market_id: Option<String>,
    #[serde(rename = "resolutionSource")]
    resolution_source: Option<String>,
    #[serde(rename = "clobTokenIds")]
    clob_token_ids: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
struct ClobOrderBookResponse {
    bids: Option<Vec<ClobOrder>>,
    asks: Option<Vec<ClobOrder>>,
}

#[derive(Debug, Deserialize)]
struct ClobOrder {
    price: Option<String>,
    size: Option<String>,
}

impl MarketManager {
    pub fn new(config: EngineConfig) -> Self {
        let manager = Self {
            markets: Arc::new(DashMap::new()),
            config,
            http_client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .unwrap(),
            ws_connected: Arc::new(Mutex::new(false)),
        };
        manager.seed_initial_markets();
        manager
    }

    fn seed_initial_markets(&self) {
        // Seed with realistic mock markets for immediate dashboard feedback
        // These get replaced when Gamma API responds
        let markets = vec![
            Market {
                id: "0x7f3a...e912".into(),
                condition_id: "0x7f3a0000e912".into(),
                question: "Will ETH hit $5,000 in Feb 2026?".into(),
                category: "Crypto".into(),
                volume: dec!(1250000),
                outcomes: vec!["YES".into(), "NO".into()],
                books: vec![
                    Self::generate_mock_book(dec!(0.505), dec!(0.510)),
                    Self::generate_mock_book(dec!(0.490), dec!(0.495)),
                ],
                end_date: None,
                is_neg_risk: false,
                neg_risk_market_id: None,
                resolution_source: None,
                active: true,
            },
            Market {
                id: "0xa4c8...b301".into(),
                condition_id: "0xa4c80000b301".into(),
                question: "Who will win the 2026 Super Bowl?".into(),
                category: "Sports".into(),
                volume: dec!(5800000),
                outcomes: vec!["Chiefs".into(), "Eagles".into(), "Lions".into()],
                books: vec![
                    Self::generate_mock_book(dec!(0.33), dec!(0.34)),
                    Self::generate_mock_book(dec!(0.32), dec!(0.33)),
                    Self::generate_mock_book(dec!(0.31), dec!(0.32)),
                ],
                end_date: None,
                is_neg_risk: true,
                neg_risk_market_id: Some("0xneg001".into()),
                resolution_source: Some("ESPN".into()),
                active: true,
            },
            Market {
                id: "0xd91b...7c44".into(),
                condition_id: "0xd91b00007c44".into(),
                question: "Will Fed cut rates in Q1 2026?".into(),
                category: "Economics".into(),
                volume: dec!(3200000),
                outcomes: vec!["YES".into(), "NO".into()],
                books: vec![
                    Self::generate_mock_book(dec!(0.62), dec!(0.635)),
                    Self::generate_mock_book(dec!(0.36), dec!(0.375)),
                ],
                end_date: None,
                is_neg_risk: false,
                neg_risk_market_id: None,
                resolution_source: Some("Federal Reserve".into()),
                active: true,
            },
            Market {
                id: "0x52ef...a8d7".into(),
                condition_id: "0x52ef0000a8d7".into(),
                question: "BTC above $120k by March 2026?".into(),
                category: "Crypto".into(),
                volume: dec!(8900000),
                outcomes: vec!["YES".into(), "NO".into()],
                books: vec![
                    Self::generate_mock_book(dec!(0.42), dec!(0.435)),
                    Self::generate_mock_book(dec!(0.56), dec!(0.575)),
                ],
                end_date: None,
                is_neg_risk: false,
                neg_risk_market_id: None,
                resolution_source: None,
                active: true,
            },
            // NegRisk multi-outcome market for CONVERT strategy
            Market {
                id: "0xneg1...conv".into(),
                condition_id: "0xneg10000conv".into(),
                question: "2026 Presidential Election Winner?".into(),
                category: "Politics".into(),
                volume: dec!(29000000),
                outcomes: vec!["Candidate A".into(), "Candidate B".into(), "Candidate C".into(), "Other".into()],
                books: vec![
                    Self::generate_mock_book(dec!(0.22), dec!(0.235)),
                    Self::generate_mock_book(dec!(0.41), dec!(0.425)),
                    Self::generate_mock_book(dec!(0.18), dec!(0.195)),
                    Self::generate_mock_book(dec!(0.08), dec!(0.095)),
                ],
                end_date: None,
                is_neg_risk: true,
                neg_risk_market_id: Some("0xneg_pres_2026".into()),
                resolution_source: Some("AP News".into()),
                active: true,
            },
            // End-stage market near resolution
            Market {
                id: "0xend1...mev1".into(),
                condition_id: "0xend10000mev1".into(),
                question: "Will AAPL report > $2 EPS in Q4 2025?".into(),
                category: "Finance".into(),
                volume: dec!(1800000),
                outcomes: vec!["YES".into(), "NO".into()],
                books: vec![
                    Self::generate_mock_book(dec!(0.965), dec!(0.975)),
                    Self::generate_mock_book(dec!(0.02), dec!(0.035)),
                ],
                end_date: Some(Utc::now() + chrono::Duration::hours(6)),
                is_neg_risk: false,
                neg_risk_market_id: None,
                resolution_source: Some("SEC filings".into()),
                active: true,
            },
        ];

        for m in markets {
            self.markets.insert(m.id.clone(), m);
        }
    }

    /// Fetch markets from Gamma API (REST fallback)
    pub async fn fetch_markets_gamma(&self) -> anyhow::Result<Vec<Market>> {
        let url = format!("{}/markets?limit=100&active=true&order=volume&ascending=false",
            self.config.polymarket_api_url);
        
        debug!("GAMMA_FETCH: {}", url);

        let resp = self.http_client.get(&url).send().await?;
        if !resp.status().is_success() {
            anyhow::bail!("Gamma API returned {}", resp.status());
        }
        
        let gamma_markets: Vec<GammaMarket> = resp.json().await?;
        let mut result = Vec::new();

        for gm in gamma_markets {
            let condition_id = gm.condition_id.unwrap_or_default();
            if condition_id.is_empty() { continue; }
            
            let outcomes = gm.outcomes.unwrap_or_else(|| vec!["YES".into(), "NO".into()]);
            let books = outcomes.iter().map(|_| OrderBook::default()).collect();

            let end_date = gm.end_date.and_then(|d| {
                chrono::DateTime::parse_from_rfc3339(&d).ok().map(|dt| dt.with_timezone(&Utc))
            });

            result.push(Market {
                id: condition_id.clone(),
                condition_id: condition_id.clone(),
                question: gm.question.unwrap_or_else(|| gm.slug.unwrap_or_default()),
                category: gm.category.unwrap_or_else(|| "Unknown".into()),
                volume: Decimal::from_f64_retain(gm.volume.unwrap_or(0.0)).unwrap_or(Decimal::ZERO),
                outcomes,
                books,
                end_date,
                is_neg_risk: gm.neg_risk.unwrap_or(false),
                neg_risk_market_id: gm.neg_risk_market_id,
                resolution_source: gm.resolution_source,
                active: gm.active.unwrap_or(true),
            });
        }

        info!("GAMMA_FETCHED: {} markets from API", result.len());
        Ok(result)
    }

    /// Sync markets: try Gamma API, fallback to jitter on existing data
    pub async fn sync_markets(&self) {
        // Try to fetch from Gamma API
        match self.fetch_markets_gamma().await {
            Ok(live_markets) if !live_markets.is_empty() => {
                for m in live_markets {
                    self.markets.insert(m.id.clone(), m);
                }
                debug!("SYNC: Updated from Gamma API");
            }
            Ok(_) => {
                // Empty response, jitter existing
                self.jitter_all_books();
            }
            Err(e) => {
                debug!("GAMMA_FALLBACK: {} — jittering mock data", e);
                self.jitter_all_books();
            }
        }
    }

    /// Start WebSocket connection to Polymarket CLOB for live order books
    pub async fn start_ws_stream(self: &Arc<Self>) {
        let ws_url = self.config.polymarket_ws_url.clone();
        let markets = self.markets.clone();
        let ws_connected = self.ws_connected.clone();

        tokio::spawn(async move {
            loop {
                info!("WS_CONNECT: Attempting {}", ws_url);
                match tokio_tungstenite::connect_async(&ws_url).await {
                    Ok((ws_stream, _)) => {
                        info!("WS_CONNECTED: Polymarket CLOB stream live");
                        *ws_connected.lock().await = true;

                        use futures_util::StreamExt;
                        let (_, mut read) = ws_stream.split();

                        while let Some(msg) = read.next().await {
                            match msg {
                                Ok(tokio_tungstenite::tungstenite::Message::Text(text)) => {
                                    // Parse WS order book updates
                                    if let Ok(update) = serde_json::from_str::<serde_json::Value>(&text) {
                                        if let Some(market_id) = update.get("market").and_then(|v| v.as_str()) {
                                            if let Some(mut market) = markets.get_mut(market_id) {
                                                // Update books from WS data
                                                if let Some(books) = update.get("books").and_then(|v| v.as_array()) {
                                                    for (idx, book_data) in books.iter().enumerate() {
                                                        if idx < market.books.len() {
                                                            if let Ok(book) = serde_json::from_value::<OrderBook>(book_data.clone()) {
                                                                market.books[idx] = book;
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                                Ok(tokio_tungstenite::tungstenite::Message::Close(_)) => {
                                    warn!("WS_CLOSED: Reconnecting...");
                                    break;
                                }
                                Err(e) => {
                                    error!("WS_ERROR: {}", e);
                                    break;
                                }
                                _ => {}
                            }
                        }
                        *ws_connected.lock().await = false;
                    }
                    Err(e) => {
                        debug!("WS_CONNECT_FAILED: {} — retrying in 5s", e);
                    }
                }
                tokio::time::sleep(tokio::time::Duration::from_secs(5)).await;
            }
        });
    }

    pub async fn is_ws_connected(&self) -> bool {
        *self.ws_connected.lock().await
    }

    fn jitter_all_books(&self) {
        use rand::Rng;
        for mut market in self.markets.iter_mut() {
            for book in market.books.iter_mut() {
                Self::jitter_book(book);
            }
        }
    }

    fn generate_mock_book(bid: Decimal, ask: Decimal) -> OrderBook {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let mut bids = Vec::new();
        let mut asks = Vec::new();
        for i in 0..10 {
            let offset = Decimal::from(i) * dec!(0.001);
            bids.push(Order {
                price: bid - offset,
                size: dec!(100.0) + Decimal::from(rng.gen_range(0u16..156)),
            });
            asks.push(Order {
                price: ask + offset,
                size: dec!(100.0) + Decimal::from(rng.gen_range(0u16..156)),
            });
        }
        OrderBook { bids, asks }
    }

    fn jitter_book(book: &mut OrderBook) {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let jitter = dec!(0.001) * Decimal::from(rng.gen_range(-2i32..=2));
        if let Some(bid) = book.bids.first_mut() {
            bid.price += jitter;
            if bid.price < dec!(0.001) { bid.price = dec!(0.001); }
        }
        if let Some(ask) = book.asks.first_mut() {
            ask.price += jitter;
            if ask.price < dec!(0.002) { ask.price = dec!(0.002); }
        }
        // Jitter sizes for visual life
        for order in book.bids.iter_mut().chain(book.asks.iter_mut()) {
            let sz_jitter = Decimal::from(rng.gen_range(-4i32..=4));
            order.size += sz_jitter;
            if order.size < dec!(20) { order.size = dec!(20); }
        }
    }
}
