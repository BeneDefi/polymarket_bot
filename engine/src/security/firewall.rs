use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{info, warn, error, debug};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};

pub struct FirewallService {
    pub rules: Arc<RwLock<Vec<FirewallRule>>>,
    pub ip_reputation: Arc<RwLock<HashMap<IpAddr, IpReputation>>>,
    pub rate_limiters: Arc<RwLock<HashMap<String, RateLimiter>>>,
    pub ddos_protection: Arc<RwLock<DdosProtection>>,
    pub config: FirewallConfig,
}

#[derive(Debug, Clone)]
pub struct FirewallConfig {
    pub enable_ip_whitelisting: bool,
    pub enable_ip_blacklisting: bool,
    pub enable_rate_limiting: bool,
    pub enable_ddos_protection: bool,
    pub enable_geofiltering: bool,
    pub default_action: FirewallAction,
    pub max_requests_per_minute: u32,
    pub max_requests_per_hour: u32,
    pub ddos_threshold: u32,
    pub ddos_window_seconds: u64,
    pub blacklist_duration_hours: u64,
    pub reputation_decay_hours: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirewallAction {
    Allow,
    Deny,
    RateLimit,
    Challenge,
    Log,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallRule {
    pub id: String,
    pub name: String,
    pub priority: u32,
    pub action: FirewallAction,
    pub conditions: Vec<FirewallCondition>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub enabled: bool,
    pub hit_count: u64,
    pub last_hit: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum FirewallCondition {
    IpAddress(IpCondition),
    UserAgent(StringCondition),
    RequestHeader(HeaderCondition),
    RequestMethod(String),
    PathPattern(String),
    TimeRange(TimeCondition),
    Geolocation(GeoCondition),
    Reputation(ReputationCondition),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpCondition {
    pub operator: IpOperator,
    pub values: Vec<IpAddr>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum IpOperator {
    Equals,
    NotEquals,
    InRange(IpAddr, IpAddr),
    InSubnet(String), // CIDR notation
    NotInSubnet(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StringCondition {
    pub operator: StringOperator,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StringOperator {
    Equals,
    NotEquals,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    Regex(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeaderCondition {
    pub name: String,
    pub operator: StringOperator,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeCondition {
    pub start_hour: u8,
    pub end_hour: u8,
    pub days_of_week: Vec<u8>, // 0 = Sunday, 6 = Saturday
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeoCondition {
    pub operator: GeoOperator,
    pub countries: Vec<String>, // ISO 3166-1 country codes
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum GeoOperator {
    In,
    NotIn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReputationCondition {
    pub operator: ReputationOperator,
    pub threshold: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ReputationOperator {
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
}

#[derive(Debug, Clone)]
pub struct IpReputation {
    pub ip: IpAddr,
    pub score: i32, // -100 to 100
    pub requests_count: u64,
    pub blocked_count: u64,
    pub last_request: Option<Instant>,
    pub first_seen: Instant,
    pub violations: Vec<Violation>,
    pub country: Option<String>,
    pub is_tor: bool,
    pub is_vpn: bool,
    pub is_datacenter: bool,
}

#[derive(Debug, Clone)]
pub struct Violation {
    pub violation_type: ViolationType,
    pub timestamp: Instant,
    pub details: String,
}

#[derive(Debug, Clone)]
pub enum ViolationType {
    RateLimitExceeded,
    SuspiciousPattern,
    MaliciousRequest,
    DdosAttack,
    BruteForceAttempt,
    InvalidPayload,
}

#[derive(Debug, Clone)]
pub struct RateLimiter {
    pub identifier: String,
    pub requests: Vec<Instant>,
    pub burst_tokens: u32,
    pub last_refill: Instant,
    pub max_requests_per_minute: u32,
    pub max_requests_per_hour: u32,
    pub hourly_requests: Vec<Instant>,
}

#[derive(Debug, Clone)]
pub struct DdosProtection {
    pub global_requests: Vec<Instant>,
    pub attack_detected: bool,
    pub attack_start: Option<Instant>,
    pub mitigation_active: bool,
    pub attack_threshold: u32,
    pub window_seconds: u64,
}

#[derive(Debug, Clone)]
pub struct FirewallContext {
    pub ip: IpAddr,
    pub user_agent: Option<String>,
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub timestamp: Instant,
    pub session_id: Option<String>,
    pub user_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FirewallResult {
    pub action: FirewallAction,
    pub rule_id: Option<String>,
    pub reason: String,
    pub rate_limit_remaining: Option<u32>,
    pub challenge_required: bool,
}

impl FirewallService {
    pub fn new(config: FirewallConfig) -> Self {
        Self {
            rules: Arc::new(RwLock::new(Vec::new())),
            ip_reputation: Arc::new(RwLock::new(HashMap::new())),
            rate_limiters: Arc::new(RwLock::new(HashMap::new())),
            ddos_protection: Arc::new(RwLock::new(DdosProtection::new(config.ddos_threshold, config.ddos_window_seconds))),
            config,
        }
    }
    
    pub async fn evaluate_request(&self, context: &FirewallContext) -> Result<FirewallResult> {
        // 1. Check DDoS protection first
        if self.config.enable_ddos_protection {
            if let Some(ddos_result) = self.check_ddos_protection(context).await? {
                return Ok(ddos_result);
            }
        }
        
        // 2. Update IP reputation
        self.update_ip_reputation(context).await;
        
        // 3. Check IP reputation
        if let Some(reputation_result) = self.check_ip_reputation(context).await? {
            return Ok(reputation_result);
        }
        
        // 4. Check rate limiting
        if self.config.enable_rate_limiting {
            if let Some(rate_limit_result) = self.check_rate_limiting(context).await? {
                return Ok(rate_limit_result);
            }
        }
        
        // 5. Evaluate firewall rules
        let rules = self.rules.read().await;
        for rule in rules.iter().filter(|r| r.enabled) {
            if self.evaluate_rule(rule, context).await? {
                // Update rule hit count
                drop(rules);
                self.update_rule_hit_count(&rule.id).await;
                
                return Ok(FirewallResult {
                    action: rule.action.clone(),
                    rule_id: Some(rule.id.clone()),
                    reason: format!("Matched rule: {}", rule.name),
                    rate_limit_remaining: None,
                    challenge_required: matches!(rule.action, FirewallAction::Challenge),
                });
            }
        }
        
        // 6. Apply default action
        Ok(FirewallResult {
            action: self.config.default_action.clone(),
            rule_id: None,
            reason: "No rules matched, applying default action".to_string(),
            rate_limit_remaining: None,
            challenge_required: false,
        })
    }
    
    async fn check_ddos_protection(&self, context: &FirewallContext) -> Result<Option<FirewallResult>> {
        let mut ddos = self.ddos_protection.write().await;
        
        let now = Instant::now();
        ddos.global_requests.retain(|&timestamp| now.duration_since(timestamp) < Duration::from_secs(ddos.window_seconds));
        ddos.global_requests.push(now);
        
        let request_count = ddos.global_requests.len() as u32;
        
        if request_count > ddos.attack_threshold {
            if !ddos.attack_detected {
                ddos.attack_detected = true;
                ddos.attack_start = Some(now);
                ddos.mitigation_active = true;
                
                warn!("DDoS attack detected! {} requests in {} seconds", request_count, ddos.window_seconds);
            }
            
            return Ok(Some(FirewallResult {
                action: FirewallAction::Deny,
                rule_id: None,
                reason: format!("DDoS protection active - {} requests detected", request_count),
                rate_limit_remaining: None,
                challenge_required: false,
            }));
        } else if ddos.attack_detected && now.duration_since(ddos.attack_start.unwrap_or(now)) > Duration::from_secs(300) {
            // Reset attack detection after 5 minutes of normal traffic
            ddos.attack_detected = false;
            ddos.attack_start = None;
            ddos.mitigation_active = false;
            
            info!("DDoS attack mitigation deactivated");
        }
        
        Ok(None)
    }
    
    async fn update_ip_reputation(&self, context: &FirewallContext) {
        let mut reputation_map = self.ip_reputation.write().await;
        
        let reputation = reputation_map.entry(context.ip).or_insert_with(|| IpReputation {
            ip: context.ip,
            score: 0,
            requests_count: 0,
            blocked_count: 0,
            last_request: None,
            first_seen: Instant::now(),
            violations: Vec::new(),
            country: self.detect_country(&context.ip),
            is_tor: self.is_tor_exit_node(&context.ip),
            is_vpn: self.is_vpn_ip(&context.ip),
            is_datacenter: self.is_datacenter_ip(&context.ip),
        });
        
        reputation.requests_count += 1;
        reputation.last_request = Some(Instant::now());
        
        // Decay reputation score over time
        let hours_since_first = reputation.first_seen.elapsed().as_secs() / 3600;
        if hours_since_first > self.config.reputation_decay_hours {
            reputation.score = (reputation.score as f32 * 0.9) as i32; // Decay by 10%
        }
        
        // Adjust score based on request patterns
        if self.is_suspicious_request(context) {
            reputation.score -= 5;
            reputation.violations.push(Violation {
                violation_type: ViolationType::SuspiciousPattern,
                timestamp: Instant::now(),
                details: "Suspicious request pattern detected".to_string(),
            });
        }
    }
    
    async fn check_ip_reputation(&self, context: &FirewallContext) -> Result<Option<FirewallResult>> {
        let reputation_map = self.ip_reputation.read().await;
        
        if let Some(reputation) = reputation_map.get(&context.ip) {
            // Block very low reputation IPs
            if reputation.score < -50 {
                return Ok(Some(FirewallResult {
                    action: FirewallAction::Deny,
                    rule_id: None,
                    reason: format!("IP reputation too low: {}", reputation.score),
                    rate_limit_remaining: None,
                    challenge_required: false,
                }));
            }
            
            // Challenge medium reputation IPs
            if reputation.score < -20 {
                return Ok(Some(FirewallResult {
                    action: FirewallAction::Challenge,
                    rule_id: None,
                    reason: format!("IP reputation requires challenge: {}", reputation.score),
                    rate_limit_remaining: None,
                    challenge_required: true,
                }));
            }
            
            // Rate limit low reputation IPs
            if reputation.score < 0 {
                return Ok(Some(FirewallResult {
                    action: FirewallAction::RateLimit,
                    rule_id: None,
                    reason: format!("IP reputation rate limited: {}", reputation.score),
                    rate_limit_remaining: Some(10), // Very low limit
                    challenge_required: false,
                }));
            }
        }
        
        Ok(None)
    }
    
    async fn check_rate_limiting(&self, context: &FirewallContext) -> Result<Option<FirewallResult>> {
        let mut rate_limiters = self.rate_limiters.write().await;
        
        let identifier = format!("{}:{}", context.ip, context.session_id.as_deref().unwrap_or("anonymous"));
        let rate_limiter = rate_limiters.entry(identifier.clone()).or_insert_with(|| RateLimiter {
            identifier: identifier.clone(),
            requests: Vec::new(),
            burst_tokens: 10,
            last_refill: Instant::now(),
            max_requests_per_minute: self.config.max_requests_per_minute,
            max_requests_per_hour: self.config.max_requests_per_hour,
            hourly_requests: Vec::new(),
        });
        
        let now = Instant::now();
        
        // Clean old requests
        rate_limiter.requests.retain(|&timestamp| now.duration_since(timestamp) < Duration::from_secs(60));
        rate_limiter.hourly_requests.retain(|&timestamp| now.duration_since(timestamp) < Duration::from_secs(3600));
        
        // Check minute limit
        if rate_limiter.requests.len() >= rate_limiter.max_requests_per_minute as usize {
            return Ok(Some(FirewallResult {
                action: FirewallAction::RateLimit,
                rule_id: None,
                reason: "Rate limit exceeded (per minute)".to_string(),
                rate_limit_remaining: Some(0),
                challenge_required: false,
            }));
        }
        
        // Check hour limit
        if rate_limiter.hourly_requests.len() >= rate_limiter.max_requests_per_hour as usize {
            return Ok(Some(FirewallResult {
                action: FirewallAction::RateLimit,
                rule_id: None,
                reason: "Rate limit exceeded (per hour)".to_string(),
                rate_limit_remaining: Some(0),
                challenge_required: false,
            }));
        }
        
        // Add current request
        rate_limiter.requests.push(now);
        rate_limiter.hourly_requests.push(now);
        
        // Calculate remaining requests
        let remaining_minute = rate_limiter.max_requests_per_minute.saturating_sub(rate_limiter.requests.len() as u32);
        let remaining_hour = rate_limiter.max_requests_per_hour.saturating_sub(rate_limiter.hourly_requests.len() as u32);
        let remaining = remaining_minute.min(remaining_hour);
        
        if remaining < rate_limiter.max_requests_per_minute / 4 {
            // Return rate limit result if we're getting close to the limit
            return Ok(Some(FirewallResult {
                action: FirewallAction::RateLimit,
                rule_id: None,
                reason: "Approaching rate limit".to_string(),
                rate_limit_remaining: Some(remaining),
                challenge_required: false,
            }));
        }
        
        Ok(None)
    }
    
    async fn evaluate_rule(&self, rule: &FirewallRule, context: &FirewallContext) -> Result<bool> {
        for condition in &rule.conditions {
            if !self.evaluate_condition(condition, context).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    
    async fn evaluate_condition(&self, condition: &FirewallCondition, context: &FirewallContext) -> Result<bool> {
        match condition {
            FirewallCondition::IpAddress(ip_cond) => self.evaluate_ip_condition(ip_cond, &context.ip).await,
            FirewallCondition::UserAgent(user_agent_cond) => {
                if let Some(ref user_agent) = context.user_agent {
                    self.evaluate_string_condition(user_agent_cond, user_agent).await
                } else {
                    Ok(false)
                }
            }
            FirewallCondition::RequestHeader(header_cond) => {
                if let Some(value) = context.headers.get(&header_cond.name) {
                    self.evaluate_string_condition(&header_cond.operator, value).await
                } else {
                    Ok(false)
                }
            }
            FirewallCondition::RequestMethod(method_cond) => Ok(context.method == *method_cond),
            FirewallCondition::PathPattern(pattern_cond) => {
                // Simple pattern matching - in production, use regex
                Ok(context.path.contains(pattern_cond))
            }
            FirewallCondition::TimeRange(time_cond) => self.evaluate_time_condition(time_cond).await,
            FirewallCondition::Geolocation(geo_cond) => {
                let country = self.detect_country(&context.ip);
                match geo_cond.operator {
                    GeoOperator::In => Ok(country.map_or(false, |c| geo_cond.countries.contains(&c))),
                    GeoOperator::NotIn => Ok(country.map_or(true, |c| !geo_cond.countries.contains(&c))),
                }
            }
            FirewallCondition::Reputation(rep_cond) => {
                let reputation_map = self.ip_reputation.read().await;
                if let Some(reputation) = reputation_map.get(&context.ip) {
                    match rep_cond.operator {
                        ReputationOperator::LessThan => Ok(reputation.score < rep_cond.threshold),
                        ReputationOperator::LessThanOrEqual => Ok(reputation.score <= rep_cond.threshold),
                        ReputationOperator::GreaterThan => Ok(reputation.score > rep_cond.threshold),
                        ReputationOperator::GreaterThanOrEqual => Ok(reputation.score >= rep_cond.threshold),
                    }
                } else {
                    Ok(false)
                }
            }
        }
    }
    
    async fn evaluate_ip_condition(&self, condition: &IpCondition, ip: &IpAddr) -> Result<bool> {
        match condition.operator {
            IpOperator::Equals => Ok(condition.values.contains(ip)),
            IpOperator::NotEquals => Ok(!condition.values.contains(ip)),
            IpOperator::InRange(start, end) => Ok(ip >= &start && ip <= &end),
            IpOperator::InSubnet(_) => {
                // TODO: Implement CIDR subnet matching
                Ok(false)
            }
            IpOperator::NotInSubnet(_) => {
                // TODO: Implement CIDR subnet matching
                Ok(true)
            }
        }
    }
    
    async fn evaluate_string_condition(&self, condition: &StringOperator, value: &str) -> Result<bool> {
        match condition {
            StringOperator::Equals => Ok(value == &condition.value),
            StringOperator::NotEquals => Ok(value != &condition.value),
            StringOperator::Contains => Ok(value.contains(&condition.value)),
            StringOperator::NotContains => Ok(!value.contains(&condition.value)),
            StringOperator::StartsWith => Ok(value.starts_with(&condition.value)),
            StringOperator::EndsWith => Ok(value.ends_with(&condition.value)),
            StringOperator::Regex(_) => {
                // TODO: Implement regex matching
                Ok(false)
            }
        }
    }
    
    async fn evaluate_time_condition(&self, condition: &TimeCondition) -> Result<bool> {
        let now = Utc::now();
        let hour = now.hour() as u8;
        let weekday = now.weekday().num_days_from_sunday() as u8;
        
        let time_match = if condition.start_hour <= condition.end_hour {
            hour >= condition.start_hour && hour <= condition.end_hour
        } else {
            hour >= condition.start_hour || hour <= condition.end_hour
        };
        
        let day_match = condition.days_of_week.is_empty() || condition.days_of_week.contains(&weekday);
        
        Ok(time_match && day_match)
    }
    
    async fn update_rule_hit_count(&self, rule_id: &str) {
        let mut rules = self.rules.write().await;
        if let Some(rule) = rules.iter_mut().find(|r| r.id == rule_id) {
            rule.hit_count += 1;
            rule.last_hit = Some(Utc::now());
        }
    }
    
    fn detect_country(&self, ip: &IpAddr) -> Option<String> {
        // TODO: Implement GeoIP lookup
        // For now, return None
        None
    }
    
    fn is_tor_exit_node(&self, ip: &IpAddr) -> bool {
        // TODO: Implement Tor exit node detection
        false
    }
    
    fn is_vpn_ip(&self, ip: &IpAddr) -> bool {
        // TODO: Implement VPN IP detection
        false
    }
    
    fn is_datacenter_ip(&self, ip: &IpAddr) -> bool {
        // TODO: Implement datacenter IP detection
        false
    }
    
    fn is_suspicious_request(&self, context: &FirewallContext) -> bool {
        // Check for suspicious patterns
        let user_agent = context.user_agent.as_deref().unwrap_or("");
        
        // Common bot user agents
        let suspicious_agents = ["bot", "crawler", "spider", "scraper"];
        for agent in &suspicious_agents {
            if user_agent.to_lowercase().contains(agent) {
                return true;
            }
        }
        
        // Check for unusual headers
        let suspicious_headers = ["x-forwarded-for", "x-real-ip", "via"];
        for header in &suspicious_headers {
            if context.headers.contains_key(*header) {
                return true;
            }
        }
        
        false
    }
    
    pub async fn add_rule(&self, rule: FirewallRule) -> Result<()> {
        let mut rules = self.rules.write().await;
        rules.push(rule);
        Ok(())
    }
    
    pub async fn remove_rule(&self, rule_id: &str) -> Result<bool> {
        let mut rules = self.rules.write().await;
        let initial_len = rules.len();
        rules.retain(|r| r.id != rule_id);
        Ok(rules.len() < initial_len)
    }
    
    pub async fn block_ip(&self, ip: IpAddr, duration_hours: u32, reason: &str) -> Result<()> {
        let rule = FirewallRule {
            id: format!("block_{}", ip),
            name: format!("Block IP {}", ip),
            priority: 1000,
            action: FirewallAction::Deny,
            conditions: vec![FirewallCondition::IpAddress(IpCondition {
                operator: IpOperator::Equals,
                values: vec![ip],
            })],
            created_at: Utc::now(),
            updated_at: Utc::now(),
            enabled: true,
            hit_count: 0,
            last_hit: None,
        };
        
        self.add_rule(rule).await?;
        
        // Update IP reputation
        let mut reputation_map = self.ip_reputation.write().await;
        if let Some(reputation) = reputation_map.get_mut(&ip) {
            reputation.score = -100;
            reputation.violations.push(Violation {
                violation_type: ViolationType::MaliciousRequest,
                timestamp: Instant::now(),
                details: reason.to_string(),
            });
        }
        
        info!("Blocked IP {} for {} hours: {}", ip, duration_hours, reason);
        Ok(())
    }
    
    pub async fn get_firewall_metrics(&self) -> FirewallMetrics {
        let rules = self.rules.read().await;
        let reputation_map = self.ip_reputation.read().await;
        let rate_limiters = self.rate_limiters.read().await;
        let ddos = self.ddos_protection.read().await;
        
        let mut rules_by_action = HashMap::new();
        let mut rules_by_status = HashMap::new();
        
        for rule in rules.iter() {
            *rules_by_action.entry(format!("{:?}", rule.action)).or_insert(0) += 1;
            *rules_by_status.entry(if rule.enabled { "enabled" } else { "disabled" }).or_insert(0) += 1;
        }
        
        let mut reputation_scores = Vec::new();
        let mut blocked_ips = 0;
        let mut suspicious_ips = 0;
        
        for reputation in reputation_map.values() {
            reputation_scores.push(reputation.score);
            if reputation.score < -50 {
                blocked_ips += 1;
            } else if reputation.score < 0 {
                suspicious_ips += 1;
            }
        }
        
        let avg_reputation = if reputation_scores.is_empty() {
            0.0
        } else {
            reputation_scores.iter().sum::<i32>() as f64 / reputation_scores.len() as f64
        };
        
        FirewallMetrics {
            total_rules: rules.len(),
            rules_by_action,
            rules_by_status,
            total_ips_tracked: reputation_map.len(),
            blocked_ips,
            suspicious_ips,
            average_reputation: avg_reputation,
            active_rate_limiters: rate_limiters.len(),
            ddos_attack_detected: ddos.attack_detected,
            total_requests_last_minute: ddos.global_requests.len(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FirewallMetrics {
    pub total_rules: usize,
    pub rules_by_action: HashMap<String, usize>,
    pub rules_by_status: HashMap<String, usize>,
    pub total_ips_tracked: usize,
    pub blocked_ips: usize,
    pub suspicious_ips: usize,
    pub average_reputation: f64,
    pub active_rate_limiters: usize,
    pub ddos_attack_detected: bool,
    pub total_requests_last_minute: usize,
}

impl DdosProtection {
    fn new(threshold: u32, window_seconds: u64) -> Self {
        Self {
            global_requests: Vec::new(),
            attack_detected: false,
            attack_start: None,
            mitigation_active: false,
            attack_threshold: threshold,
            window_seconds,
        }
    }
}

impl Default for FirewallConfig {
    fn default() -> Self {
        Self {
            enable_ip_whitelisting: false,
            enable_ip_blacklisting: true,
            enable_rate_limiting: true,
            enable_ddos_protection: true,
            enable_geofiltering: false,
            default_action: FirewallAction::Allow,
            max_requests_per_minute: 100,
            max_requests_per_hour: 1000,
            ddos_threshold: 10000,
            ddos_window_seconds: 60,
            blacklist_duration_hours: 24,
            reputation_decay_hours: 168, // 1 week
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_firewall_basic_evaluation() {
        let config = FirewallConfig::default();
        let firewall = FirewallService::new(config);
        
        let context = FirewallContext {
            ip: "127.0.0.1".parse().unwrap(),
            user_agent: Some("Mozilla/5.0".to_string()),
            method: "GET".to_string(),
            path: "/api/markets".to_string(),
            headers: HashMap::new(),
            timestamp: Instant::now(),
            session_id: None,
            user_id: None,
        };
        
        let result = firewall.evaluate_request(&context).await.unwrap();
        assert_eq!(result.action, FirewallAction::Allow);
    }
    
    #[tokio::test]
    async fn test_rate_limiting() {
        let mut config = FirewallConfig::default();
        config.max_requests_per_minute = 2;
        
        let firewall = FirewallService::new(config);
        
        let context = FirewallContext {
            ip: "127.0.0.1".parse().unwrap(),
            user_agent: Some("test".to_string()),
            method: "GET".to_string(),
            path: "/test".to_string(),
            headers: HashMap::new(),
            timestamp: Instant::now(),
            session_id: Some("session1".to_string()),
            user_id: None,
        };
        
        // First request should pass
        let result1 = firewall.evaluate_request(&context).await.unwrap();
        assert_eq!(result1.action, FirewallAction::Allow);
        
        // Second request should pass
        let result2 = firewall.evaluate_request(&context).await.unwrap();
        assert_eq!(result2.action, FirewallAction::Allow);
        
        // Third request should be rate limited
        let result3 = firewall.evaluate_request(&context).await.unwrap();
        assert_eq!(result3.action, FirewallAction::RateLimit);
    }
    
    #[tokio::test]
    async fn test_ip_blocking() {
        let config = FirewallConfig::default();
        let firewall = FirewallService::new(config);
        
        let ip: IpAddr = "192.168.1.100".parse().unwrap();
        
        // Block the IP
        firewall.block_ip(ip, 24, "Test block").await.unwrap();
        
        let context = FirewallContext {
            ip,
            user_agent: Some("test".to_string()),
            method: "GET".to_string(),
            path: "/test".to_string(),
            headers: HashMap::new(),
            timestamp: Instant::now(),
            session_id: None,
            user_id: None,
        };
        
        let result = firewall.evaluate_request(&context).await.unwrap();
        assert_eq!(result.action, FirewallAction::Deny);
    }
}
