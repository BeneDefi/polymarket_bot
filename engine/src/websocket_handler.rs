//! WebSocket handler for real-time market data and order book updates

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};
use tokio_tungstenite::{tungstenite::Message, WebSocketStream};
use futures::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use anyhow::Result;

use crate::polymarket::{PolymarketClient, ClobOrderBook, PriceLevel};
use crate::types::{Market, OrderBook, Order};

/// WebSocket message types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum WsMessage {
    /// Order book update
    OrderBookUpdate {
        token_id: String,
        bids: Vec<PriceLevel>,
        asks: Vec<PriceLevel>,
        timestamp: chrono::DateTime<chrono::Utc>,
    },
    /// Market data update
    MarketUpdate {
        market_id: String,
        market: Market,
    },
    /// Arbitrage opportunity detected
    OpportunityDetected {
        opportunity: crate::types::ArbOpportunity,
    },
    /// Execution update
    ExecutionUpdate {
        execution: crate::types::ExecutionRecord,
    },
    /// System status
    SystemStatus {
        status: String,
        message: String,
        timestamp: chrono::DateTime<chrono::Utc>,
    },
    /// Heartbeat
    Heartbeat {
        timestamp: chrono::DateTime<chrono::Utc>,
    },
}

/// WebSocket connection manager
#[derive(Clone)]
pub struct WebSocketManager {
    connections: Arc<RwLock<HashMap<String, tokio::sync::mpsc::UnboundedSender<WsMessage>>>>,
    polymarket_client: Arc<PolymarketClient>,
}

impl WebSocketManager {
    /// Create new WebSocket manager
    pub fn new(polymarket_client: Arc<PolymarketClient>) -> Self {
        Self {
            connections: Arc::new(RwLock::new(HashMap::new())),
            polymarket_client,
        }
    }

    /// Handle new WebSocket connection
    pub async fn handle_connection(
        &self,
        mut ws_stream: WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
        connection_id: String,
    ) -> Result<()> {
        let (mut ws_sender, mut ws_receiver) = ws_stream.split();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<WsMessage>();

        // Add connection to manager
        {
            let mut connections = self.connections.write().await;
            connections.insert(connection_id.clone(), tx);
        }

        // Send initial connection message
        let welcome_msg = WsMessage::SystemStatus {
            status: "connected".to_string(),
            message: "Connected to PolyArb Engine WebSocket".to_string(),
            timestamp: chrono::Utc::now(),
        };

        if let Ok(msg_json) = serde_json::to_string(&welcome_msg) {
            let _ = ws_sender.send(Message::Text(msg_json)).await;
        }

        // Start monitoring tasks
        let manager_clone = self.clone();
        let _connection_id_clone = connection_id.clone();
        
        // Task to send messages from channel to WebSocket
        let send_task = tokio::spawn(async move {
            while let Some(msg) = rx.recv().await {
                if let Ok(msg_json) = serde_json::to_string(&msg) {
                    if ws_sender.send(Message::Text(msg_json)).await.is_err() {
                        break;
                    }
                }
            }
        });

        // Task to monitor order books
        let monitor_task = tokio::spawn(async move {
            let mut interval = tokio::time::interval(tokio::time::Duration::from_millis(500));
            
            loop {
                interval.tick().await;
                
                // Get active markets to monitor
                let markets_to_monitor = vec![
                    "0x1234567890123456789012345678901234567890".to_string(), // Example token IDs
                    "0x0987654321098765432109876543210987654321".to_string(),
                ];

                for token_id in markets_to_monitor {
                    match manager_clone.polymarket_client.fetch_order_book(&token_id).await {
                        Ok(order_book) => {
                            let update_msg = WsMessage::OrderBookUpdate {
                                token_id: token_id.clone(),
                                bids: order_book.bids,
                                asks: order_book.asks,
                                timestamp: order_book.last_updated,
                            };

                            // Send to all connections
                            let connections = manager_clone.connections.read().await;
                            for (_, sender) in connections.iter() {
                                let _ = sender.send(update_msg.clone());
                            }
                        }
                        Err(e) => {
                            tracing::warn!("Failed to fetch order book for {}: {}", token_id, e);
                        }
                    }
                }

                // Send heartbeat
                let heartbeat = WsMessage::Heartbeat {
                    timestamp: chrono::Utc::now(),
                };
                
                let connections = manager_clone.connections.read().await;
                for (_, sender) in connections.iter() {
                    let _ = sender.send(heartbeat.clone());
                }
            }
        });

        // Handle incoming WebSocket messages
        while let Some(msg) = ws_receiver.next().await {
            match msg {
                Ok(Message::Text(text)) => {
                    if let Ok(client_msg) = serde_json::from_str::<ClientMessage>(&text) {
                        self.handle_client_message(client_msg, &connection_id).await;
                    }
                }
                Ok(Message::Close(_)) => {
                    break;
                }
                Err(e) => {
                    tracing::warn!("WebSocket error: {}", e);
                    break;
                }
                _ => {}
            }
        }

        // Cleanup connection
        {
            let mut connections = self.connections.write().await;
            connections.remove(&connection_id);
        }

        send_task.abort();
        monitor_task.abort();

        Ok(())
    }

    /// Handle messages from clients
    async fn handle_client_message(&self, msg: ClientMessage, connection_id: &str) {
        match msg {
            ClientMessage::Subscribe { markets } => {
                tracing::info!("Client {} subscribed to markets: {:?}", connection_id, markets);
                // TODO: Implement market-specific subscriptions
            }
            ClientMessage::Unsubscribe { markets } => {
                tracing::info!("Client {} unsubscribed from markets: {:?}", connection_id, markets);
                // TODO: Implement market-specific unsubscriptions
            }
            ClientMessage::Ping => {
                let pong = WsMessage::SystemStatus {
                    status: "pong".to_string(),
                    message: "Pong response".to_string(),
                    timestamp: chrono::Utc::now(),
                };
                
                let connections = self.connections.read().await;
                if let Some(sender) = connections.get(connection_id) {
                    let _ = sender.send(pong);
                }
            }
        }
    }

    /// Broadcast message to all connected clients
    pub async fn broadcast(&self, message: WsMessage) {
        let connections = self.connections.read().await;
        for (_, sender) in connections.iter() {
            let _ = sender.send(message.clone());
        }
    }

    /// Get number of connected clients
    pub async fn connection_count(&self) -> usize {
        let connections = self.connections.read().await;
        connections.len()
    }
}

/// Client message types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "data")]
pub enum ClientMessage {
    /// Subscribe to market updates
    Subscribe {
        markets: Vec<String>,
    },
    /// Unsubscribe from market updates
    Unsubscribe {
        markets: Vec<String>,
    },
    /// Ping message
    Ping,
}

/// WebSocket route handler for Axum (simplified version without ws feature)
pub async fn websocket_handler(
    _state: axum::extract::State<crate::api::AppState>,
) -> axum::response::Response {
    axum::response::Json(serde_json::json!({
        "error": "WebSocket support requires axum ws feature",
        "message": "WebSocket endpoint not available in current build"
    }))
}

// Remove unused function to avoid compilation errors
// async fn handle_websocket(
//     mut socket: axum::extract::ws::WebSocket,
//     state: crate::api::AppState,
// ) {
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ws_message_serialization() {
        let msg = WsMessage::Heartbeat {
            timestamp: chrono::Utc::now(),
        };
        
        let serialized = serde_json::to_string(&msg);
        assert!(serialized.is_ok());
    }

    #[test]
    fn test_client_message_deserialization() {
        let ping_msg = serde_json::json!({
            "type": "Ping"
        });
        
        let msg: Result<ClientMessage, _> = serde_json::from_value(ping_msg);
        assert!(msg.is_ok());
        
        if let Ok(ClientMessage::Ping) = msg {
            // Test passed
        } else {
            panic!("Expected Ping message");
        }
    }
}
