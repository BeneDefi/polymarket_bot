use axum::{
    routing::{get, post},
    Router, Json, extract::State,
    http::{StatusCode, HeaderMap},
    response::IntoResponse,
    middleware::{self, Next},
    http::Request,
    body::Body,
};
use serde_json::json;
use std::sync::Arc;
use tokio::sync::Mutex;
use crate::types::{EngineState, ArbOpportunity};
use crate::market::MarketManager;
use crate::executor::Executor;
use crate::risk::RiskEngine;
use crate::mempool_monitor::MempoolMonitor;
use crate::latency_optimizer::LatencyOptimizer;
use crate::monitoring::MonitoringSystem;
pub mod health;
use tower_http::cors::{Any, CorsLayer};

#[derive(Clone)]
pub struct AppState {
    pub engine_state: Arc<Mutex<EngineState>>,
    pub market_manager: Arc<MarketManager>,
    pub executor: Arc<Executor>,
    pub opportunities: Arc<Mutex<Vec<ArbOpportunity>>>,
    pub risk_engine: Arc<RiskEngine>,
    pub mempool_monitor: Arc<MempoolMonitor>,
    pub latency_optimizer: Arc<LatencyOptimizer>,
    pub monitoring_system: Arc<MonitoringSystem>,
}

pub fn create_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/markets", get(get_markets))
        .route("/opportunities", get(get_opportunities))
        .route("/executions", get(get_executions))
        .route("/stats", get(get_stats))
        .route("/toggle", post(toggle_engine))
        .route("/health", get(health::health_check))
        .layer(middleware::from_fn(auth_middleware))
        .layer(cors)
        .with_state(state)
}

async fn auth_middleware(
    headers: HeaderMap,
    request: Request<Body>,
    next: Next,
) -> Result<impl IntoResponse, StatusCode> {
    let api_key = std::env::var("ENGINE_API_KEY")
        .unwrap_or_else(|_| "poly_admin_key".to_string());
    
    // Allow all public mod health checks without authentication
    if request.uri().path() == "/health" {
        return Ok(next.run(request).await);
    }
    
    if let Some(key) = headers.get("x-api-key") {
        if key.to_str().unwrap_or("") == api_key {
            return Ok(next.run(request).await);
        }
    }
    
    Err(StatusCode::UNAUTHORIZED)
}

async fn get_markets(State(state): State<AppState>) -> impl IntoResponse {
    let markets: Vec<_> = state.market_manager.markets.iter().map(|m| m.value().clone()).collect();
    Json(markets)
}

async fn get_opportunities(State(state): State<AppState>) -> impl IntoResponse {
    let opps = state.opportunities.lock().await;
    Json(opps.clone())
}

async fn get_executions(State(state): State<AppState>) -> impl IntoResponse {
    let execs: Vec<_> = state.executor.executions.iter().map(|e| e.value().clone()).collect();
    Json(execs)
}

async fn get_stats(State(state): State<AppState>) -> impl IntoResponse {
    let stats = state.executor.stats.lock().await;
    Json(stats.clone())
}

async fn toggle_engine(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> impl IntoResponse {
    let mut engine = state.engine_state.lock().await;
    if let Some(enabled) = payload["enabled"].as_bool() {
        engine.auto_execute = enabled;
        return (StatusCode::OK, Json(json!({ "status": "success", "enabled": enabled })));
    }
    (StatusCode::BAD_REQUEST, Json(json!({ "error": "invalid payload" })))
}
