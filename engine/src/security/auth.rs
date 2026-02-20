use crate::types::EngineConfig;
use alloy::primitives::{Address, B256};
use chrono::{DateTime, Utc, Duration};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{info, warn, error, debug};
use anyhow::{Result, anyhow};
use uuid::Uuid;

pub struct AuthenticationService {
    pub jwt_secret: EncodingKey,
    pub jwt_decoding_key: DecodingKey,
    pub api_keys: Arc<RwLock<HashMap<String, ApiKey>>>,
    pub sessions: Arc<RwLock<HashMap<String, Session>>>,
    pub rate_limits: Arc<RwLock<HashMap<String, RateLimit>>>,
    pub config: SecurityConfig,
}

#[derive(Debug, Clone)]
pub struct SecurityConfig {
    pub jwt_expiration_hours: i64,
    pub max_api_keys: usize,
    pub rate_limit_requests_per_minute: u32,
    pub rate_limit_burst_size: u32,
    pub max_concurrent_sessions: usize,
    pub session_timeout_minutes: i64,
    pub require_2fa: bool,
    pub ip_whitelist: Vec<String>,
    pub audit_log_retention_days: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKey {
    pub id: String,
    pub key_hash: String, // SHA-256 hash of the actual key
    pub name: String,
    pub permissions: Vec<Permission>,
    pub rate_limit_tier: RateLimitTier,
    pub created_at: DateTime<Utc>,
    pub last_used: Option<DateTime<Utc>>,
    pub is_active: bool,
    pub allowed_ips: Vec<String>,
    pub usage_count: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub user_id: String,
    pub api_key_id: String,
    pub permissions: Vec<Permission>,
    pub created_at: DateTime<Utc>,
    pub last_activity: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub ip_address: String,
    pub user_agent: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimit {
    pub requests: Vec<DateTime<Utc>>,
    pub burst_tokens: u32,
    pub last_refill: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Permission {
    ReadMarkets,
    ReadOpportunities,
    ExecuteTrades,
    ReadExecutions,
    ManageRisk,
    ViewMetrics,
    ManageApiKeys,
    AdminAccess,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RateLimitTier {
    Basic,      // 100 req/min
    Standard,   // 500 req/min
    Premium,    // 2000 req/min
    Enterprise, // 10000 req/min
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String, // Subject (user ID)
    pub api_key_id: String,
    pub permissions: Vec<Permission>,
    pub tier: RateLimitTier,
    pub iat: i64, // Issued at
    pub exp: i64, // Expiration
    pub jti: String, // JWT ID
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthResult {
    pub is_authenticated: bool,
    pub permissions: Vec<Permission>,
    pub rate_limit_tier: RateLimitTier,
    pub session_id: String,
    pub user_id: String,
    pub remaining_requests: u32,
}

impl AuthenticationService {
    pub fn new(config: SecurityConfig) -> Result<Self> {
        let jwt_secret = std::env::var("JWT_SECRET")
            .map_err(|_| anyhow!("JWT_SECRET environment variable not set"))?;
        
        if jwt_secret.len() < 32 {
            return Err(anyhow!("JWT_SECRET must be at least 32 characters"));
        }
        
        let jwt_secret = EncodingKey::from_secret(jwt_secret.as_bytes());
        let jwt_decoding_key = DecodingKey::from_secret(jwt_secret.as_ref().secret());
        
        Ok(Self {
            jwt_secret,
            jwt_decoding_key,
            api_keys: Arc::new(RwLock::new(HashMap::new())),
            sessions: Arc::new(RwLock::new(HashMap::new())),
            rate_limits: Arc::new(RwLock::new(HashMap::new())),
            config,
        })
    }
    
    pub async fn generate_api_key(&self, name: String, permissions: Vec<Permission>, tier: RateLimitTier) -> Result<String> {
        let mut api_keys = self.api_keys.write().await;
        
        if api_keys.len() >= self.config.max_api_keys {
            return Err(anyhow!("Maximum number of API keys reached"));
        }
        
        let key_id = Uuid::new_v4().to_string();
        let raw_key = format!("polyarb_{}", Uuid::new_v4());
        let key_hash = self.hash_api_key(&raw_key)?;
        
        let api_key = ApiKey {
            id: key_id.clone(),
            key_hash,
            name,
            permissions: permissions.clone(),
            rate_limit_tier: tier.clone(),
            created_at: Utc::now(),
            last_used: None,
            is_active: true,
            allowed_ips: vec![], // Allow all IPs by default
            usage_count: 0,
        };
        
        api_keys.insert(key_id, api_key);
        
        info!("Generated new API key: {} with permissions: {:?}", key_id, permissions);
        
        Ok(raw_key)
    }
    
    pub async fn authenticate_request(&self, api_key: &str, ip_address: &str, user_agent: &str) -> Result<AuthResult> {
        // 1. Validate API key
        let key_hash = self.hash_api_key(api_key)?;
        let api_key_info = self.find_api_key_by_hash(&key_hash).await?;
        
        if !api_key_info.is_active {
            return Err(anyhow!("API key is inactive"));
        }
        
        // 2. Check IP whitelist
        if !self.config.ip_whitelist.is_empty() && !self.config.ip_whitelist.contains(&ip_address.to_string()) {
            if !api_key_info.allowed_ips.contains(&ip_address.to_string()) {
                return Err(anyhow!("IP address not whitelisted"));
            }
        }
        
        // 3. Check rate limiting
        self.check_rate_limit(&api_key_info.id, &api_key_info.rate_limit_tier).await?;
        
        // 4. Create or update session
        let session = self.get_or_create_session(&api_key_info, ip_address, user_agent).await?;
        
        // 5. Generate JWT token
        let token = self.generate_jwt_token(&session, &api_key_info).await?;
        
        // 6. Update last used timestamp
        self.update_api_key_usage(&api_key_info.id).await;
        
        let remaining_requests = self.get_remaining_requests(&api_key_info.id, &api_key_info.rate_limit_tier).await?;
        
        Ok(AuthResult {
            is_authenticated: true,
            permissions: api_key_info.permissions.clone(),
            rate_limit_tier: api_key_info.rate_limit_tier.clone(),
            session_id: session.id,
            user_id: session.user_id,
            remaining_requests,
        })
    }
    
    pub async fn validate_jwt_token(&self, token: &str) -> Result<Claims> {
        let token_data = decode::<Claims>(
            token,
            &self.jwt_decoding_key,
            &Validation::new(Algorithm::HS256),
        )?;
        
        let claims = token_data.claims;
        
        // Check if session is still valid
        let sessions = self.sessions.read().await;
        if let Some(session) = sessions.get(&claims.session_id) {
            if !session.is_active || Utc::now() > session.expires_at {
                return Err(anyhow!("Session expired or inactive"));
            }
        } else {
            return Err(anyhow!("Session not found"));
        }
        
        Ok(claims)
    }
    
    pub async fn revoke_api_key(&self, key_id: &str) -> Result<()> {
        let mut api_keys = self.api_keys.write().await;
        if let Some(api_key) = api_keys.get_mut(key_id) {
            api_key.is_active = false;
            
            // Revoke all sessions for this API key
            let mut sessions = self.sessions.write().await;
            sessions.retain(|_, session| session.api_key_id != key_id);
            
            info!("Revoked API key: {}", key_id);
            Ok(())
        } else {
            Err(anyhow!("API key not found"))
        }
    }
    
    async fn hash_api_key(&self, api_key: &str) -> Result<String> {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(api_key.as_bytes());
        Ok(format!("{:x}", hasher.finalize()))
    }
    
    async fn find_api_key_by_hash(&self, key_hash: &str) -> Result<ApiKey> {
        let api_keys = self.api_keys.read().await;
        
        for api_key in api_keys.values() {
            if api_key.key_hash == key_hash {
                return Ok(api_key.clone());
            }
        }
        
        Err(anyhow!("Invalid API key"))
    }
    
    async fn check_rate_limit(&self, api_key_id: &str, tier: &RateLimitTier) -> Result<()> {
        let mut rate_limits = self.rate_limits.write().await;
        let now = Utc::now();
        
        let rate_limit = rate_limits.entry(api_key_id.to_string()).or_insert_with(|| RateLimit {
            requests: Vec::new(),
            burst_tokens: self.get_burst_size(tier),
            last_refill: now,
        });
        
        // Clean old requests (older than 1 minute)
        rate_limit.requests.retain(|&timestamp| timestamp > now - Duration::minutes(1));
        
        let requests_per_minute = self.get_requests_per_minute(tier);
        
        if rate_limit.requests.len() >= requests_per_minute as usize {
            return Err(anyhow!("Rate limit exceeded"));
        }
        
        // Add current request
        rate_limit.requests.push(now);
        
        Ok(())
    }
    
    async fn get_or_create_session(&self, api_key: &ApiKey, ip_address: &str, user_agent: &str) -> Result<Session> {
        let mut sessions = self.sessions.write().await;
        
        // Clean expired sessions
        let now = Utc::now();
        sessions.retain(|_, session| session.expires_at > now);
        
        // Check if we have too many active sessions
        if sessions.len() >= self.config.max_concurrent_sessions {
            // Remove oldest session
            if let Some(oldest_key) = sessions
                .iter()
                .min_by_key(|(_, session)| session.created_at)
                .map(|(key, _)| key.clone()) {
                sessions.remove(&oldest_key);
            }
        }
        
        // Create new session
        let session_id = Uuid::new_v4().to_string();
        let expires_at = now + Duration::minutes(self.config.session_timeout_minutes);
        
        let session = Session {
            id: session_id.clone(),
            user_id: format!("user_{}", api_key.id),
            api_key_id: api_key.id.clone(),
            permissions: api_key.permissions.clone(),
            created_at: now,
            last_activity: now,
            expires_at,
            ip_address: ip_address.to_string(),
            user_agent: user_agent.to_string(),
            is_active: true,
        };
        
        sessions.insert(session_id.clone(), session.clone());
        
        Ok(session)
    }
    
    async fn generate_jwt_token(&self, session: &Session, api_key: &ApiKey) -> Result<String> {
        let now = Utc::now();
        let exp = now + Duration::hours(self.config.jwt_expiration_hours);
        
        let claims = Claims {
            sub: session.user_id.clone(),
            api_key_id: api_key.id.clone(),
            permissions: session.permissions.clone(),
            tier: api_key.rate_limit_tier.clone(),
            iat: now.timestamp(),
            exp: exp.timestamp(),
            jti: Uuid::new_v4().to_string(),
            session_id: session.id.clone(),
        };
        
        let header = Header::default();
        let token = encode(&header, &claims, &self.jwt_secret)?;
        
        Ok(token)
    }
    
    async fn update_api_key_usage(&self, key_id: &str) -> Result<()> {
        let mut api_keys = self.api_keys.write().await;
        if let Some(api_key) = api_keys.get_mut(key_id) {
            api_key.last_used = Some(Utc::now());
            api_key.usage_count += 1;
        }
        Ok(())
    }
    
    async fn get_remaining_requests(&self, api_key_id: &str, tier: &RateLimitTier) -> Result<u32> {
        let rate_limits = self.rate_limits.read().await;
        let now = Utc::now();
        
        if let Some(rate_limit) = rate_limits.get(api_key_id) {
            let recent_requests = rate_limit.requests
                .iter()
                .filter(|&&timestamp| timestamp > now - Duration::minutes(1))
                .count();
            
            let total_allowed = self.get_requests_per_minute(tier);
            let remaining = total_allowed.saturating_sub(recent_requests as u32);
            
            Ok(remaining)
        } else {
            Ok(self.get_requests_per_minute(tier))
        }
    }
    
    fn get_requests_per_minute(&self, tier: &RateLimitTier) -> u32 {
        match tier {
            RateLimitTier::Basic => self.config.rate_limit_requests_per_minute,
            RateLimitTier::Standard => self.config.rate_limit_requests_per_minute * 5,
            RateLimitTier::Premium => self.config.rate_limit_requests_per_minute * 20,
            RateLimitTier::Enterprise => self.config.rate_limit_requests_per_minute * 100,
        }
    }
    
    fn get_burst_size(&self, tier: &RateLimitTier) -> u32 {
        match tier {
            RateLimitTier::Basic => 10,
            RateLimitTier::Standard => 50,
            RateLimitTier::Premium => 200,
            RateLimitTier::Enterprise => 1000,
        }
    }
    
    pub async fn cleanup_expired_data(&self) -> Result<()> {
        let now = Utc::now();
        
        // Clean expired sessions
        {
            let mut sessions = self.sessions.write().await;
            let before_count = sessions.len();
            sessions.retain(|_, session| session.expires_at > now);
            let after_count = sessions.len();
            
            if before_count != after_count {
                info!("Cleaned up {} expired sessions", before_count - after_count);
            }
        }
        
        // Clean old rate limit data
        {
            let mut rate_limits = self.rate_limits.write().await;
            let cutoff = now - Duration::hours(1);
            
            for rate_limit in rate_limits.values_mut() {
                rate_limit.requests.retain(|&timestamp| timestamp > cutoff);
            }
        }
        
        Ok(())
    }
    
    pub async fn get_security_metrics(&self) -> SecurityMetrics {
        let api_keys = self.api_keys.read().await;
        let sessions = self.sessions.read().await;
        let rate_limits = self.rate_limits.read().await;
        
        let active_api_keys = api_keys.values().filter(|k| k.is_active).count();
        let total_usage: u64 = api_keys.values().map(|k| k.usage_count).sum();
        
        SecurityMetrics {
            total_api_keys: api_keys.len(),
            active_api_keys,
            active_sessions: sessions.len(),
            total_requests_last_hour: rate_limits.values()
                .map(|r| r.requests.len())
                .sum(),
            total_usage,
            average_requests_per_minute: if rate_limits.is_empty() { 0.0 } else {
                rate_limits.values()
                    .map(|r| r.requests.len() as f64)
                    .sum::<f64>() / rate_limits.len() as f64
            },
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityMetrics {
    pub total_api_keys: usize,
    pub active_api_keys: usize,
    pub active_sessions: usize,
    pub total_requests_last_hour: usize,
    pub total_usage: u64,
    pub average_requests_per_minute: f64,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            jwt_expiration_hours: 24,
            max_api_keys: 100,
            rate_limit_requests_per_minute: 100,
            rate_limit_burst_size: 10,
            max_concurrent_sessions: 1000,
            session_timeout_minutes: 60,
            require_2fa: false,
            ip_whitelist: vec![],
            audit_log_retention_days: 90,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_api_key_generation() {
        let config = SecurityConfig::default();
        let auth_service = AuthenticationService::new(config).unwrap();
        
        let permissions = vec![Permission::ReadMarkets, Permission::ReadOpportunities];
        let api_key = auth_service.generate_api_key(
            "test-key".to_string(),
            permissions,
            RateLimitTier::Standard,
        ).await.unwrap();
        
        assert!(api_key.starts_with("polyarb_"));
        assert!(api_key.len() > 40);
    }
    
    #[tokio::test]
    async fn test_authentication_flow() {
        let config = SecurityConfig::default();
        let auth_service = AuthenticationService::new(config).unwrap();
        
        // Generate API key
        let permissions = vec![Permission::ReadMarkets];
        let api_key = auth_service.generate_api_key(
            "test-key".to_string(),
            permissions.clone(),
            RateLimitTier::Basic,
        ).await.unwrap();
        
        // Authenticate
        let result = auth_service.authenticate_request(
            &api_key,
            "127.0.0.1",
            "test-agent",
        ).await.unwrap();
        
        assert!(result.is_authenticated);
        assert_eq!(result.permissions, permissions);
        assert_eq!(result.rate_limit_tier, RateLimitTier::Basic);
    }
    
    #[tokio::test]
    async fn test_rate_limiting() {
        let mut config = SecurityConfig::default();
        config.rate_limit_requests_per_minute = 2; // Very low for testing
        
        let auth_service = AuthenticationService::new(config).unwrap();
        
        let permissions = vec![Permission::ReadMarkets];
        let api_key = auth_service.generate_api_key(
            "test-key".to_string(),
            permissions,
            RateLimitTier::Basic,
        ).await.unwrap();
        
        // First request should succeed
        auth_service.authenticate_request(&api_key, "127.0.0.1", "test-agent").await.unwrap();
        
        // Second request should succeed
        auth_service.authenticate_request(&api_key, "127.0.0.1", "test-agent").await.unwrap();
        
        // Third request should fail
        let result = auth_service.authenticate_request(&api_key, "127.0.0.1", "test-agent").await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Rate limit exceeded"));
    }
}
