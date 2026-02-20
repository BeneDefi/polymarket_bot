use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use aes_gcm::aead::{Aead, OsRng};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::password_hash::{rand_core::OsRng as ArgonRng, SaltString};
use ring::signature::{Ed25519KeyPair, KeyPair, Signature, UnparsedPublicKey, ED25519};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use tokio::sync::RwLock;
use std::sync::Arc;
use tracing::{info, warn, error, debug};
use anyhow::{Result, anyhow};
use base64::{Engine as _, engine::general_purpose};

pub struct EncryptionService {
    pub master_key: Aes256Gcm,
    pub key_ring: Arc<RwLock<HashMap<String, EncryptionKey>>>,
    pub config: EncryptionConfig,
    pub rng: SystemRandom,
}

#[derive(Debug, Clone)]
pub struct EncryptionConfig {
    pub key_rotation_hours: u64,
    pub max_keys_in_ring: usize,
    pub encryption_algorithm: EncryptionAlgorithm,
    pub key_derivation_iterations: u32,
    pub secure_delete: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncryptionAlgorithm {
    AES256_GCM,
    ChaCha20_Poly1305,
}

#[derive(Debug, Clone)]
pub struct EncryptionKey {
    pub id: String,
    pub key: Vec<u8>,
    pub algorithm: EncryptionAlgorithm,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub is_active: bool,
    pub usage_count: u64,
    pub max_uses: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedData {
    pub key_id: String,
    pub nonce: String,
    pub ciphertext: String,
    pub algorithm: EncryptionAlgorithm,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DigitalSignature {
    pub signature: String,
    pub public_key: String,
    pub algorithm: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub message_hash: String,
}

impl EncryptionService {
    pub fn new(config: EncryptionConfig) -> Result<Self> {
        let master_key_bytes = Self::generate_master_key()?;
        let master_key = Aes256Gcm::new_from_slice(&master_key_bytes)?;
        
        Ok(Self {
            master_key,
            key_ring: Arc::new(RwLock::new(HashMap::new())),
            config,
            rng: SystemRandom::new(),
        })
    }
    
    pub fn generate_master_key() -> Result<Vec<u8>> {
        let mut key = vec![0u8; 32]; // 256 bits for AES-256
        let rng = SystemRandom::new();
        rng.fill(&mut key)?;
        Ok(key)
    }
    
    pub async fn encrypt_data(&self, data: &[u8], key_id: Option<&str>) -> Result<EncryptedData> {
        let encryption_key = if let Some(key_id) = key_id {
            self.get_key_by_id(key_id).await?
        } else {
            self.get_or_create_active_key().await?
        };
        
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let ciphertext = match encryption_key.algorithm {
            EncryptionAlgorithm::AES256_GCM => {
                let key = Aes256Gcm::new_from_slice(&encryption_key.key)?;
                key.encrypt(&nonce, data)
                    .map_err(|e| anyhow!("Encryption failed: {}", e))?
            }
            EncryptionAlgorithm::ChaCha20_Poly1305 => {
                // Implementation would go here
                return Err(anyhow!("ChaCha20-Poly1305 not yet implemented"));
            }
        };
        
        // Update usage count
        self.update_key_usage(&encryption_key.id).await;
        
        Ok(EncryptedData {
            key_id: encryption_key.id,
            nonce: general_purpose::STANDARD.encode(&nonce),
            ciphertext: general_purpose::STANDARD.encode(&ciphertext),
            algorithm: encryption_key.algorithm,
            created_at: chrono::Utc::now(),
        })
    }
    
    pub async fn decrypt_data(&self, encrypted_data: &EncryptedData) -> Result<Vec<u8>> {
        let encryption_key = self.get_key_by_id(&encrypted_data.key_id).await?;
        
        let nonce = general_purpose::STANDARD.decode(&encrypted_data.nonce)?;
        let nonce = Nonce::from_slice(&nonce);
        
        let ciphertext = general_purpose::STANDARD.decode(&encrypted_data.ciphertext)?;
        
        let plaintext = match encryption_key.algorithm {
            EncryptionAlgorithm::AES256_GCM => {
                let key = Aes256Gcm::new_from_slice(&encryption_key.key)?;
                key.decrypt(nonce, ciphertext.as_slice())
                    .map_err(|e| anyhow!("Decryption failed: {}", e))?
            }
            EncryptionAlgorithm::ChaCha20_Poly1305 => {
                return Err(anyhow!("ChaCha20-Poly1305 not yet implemented"));
            }
        };
        
        Ok(plaintext)
    }
    
    pub async fn encrypt_private_key(&self, private_key: &[u8], password: &str) -> Result<EncryptedData> {
        // Derive encryption key from password
        let salt = SaltString::generate(&mut ArgonRng);
        let argon2 = Argon2::default();
        
        let password_hash = argon2.hash_password(password.as_bytes(), &salt)?;
        let derived_key = self.extract_key_from_hash(&password_hash)?;
        
        // Use derived key for encryption
        let temp_key = Aes256Gcm::new_from_slice(&derived_key)?;
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let ciphertext = temp_key.encrypt(&nonce, private_key)
            .map_err(|e| anyhow!("Private key encryption failed: {}", e))?;
        
        Ok(EncryptedData {
            key_id: "password_derived".to_string(),
            nonce: general_purpose::STANDARD.encode(&nonce),
            ciphertext: general_purpose::STANDARD.encode(&ciphertext),
            algorithm: EncryptionAlgorithm::AES256_GCM,
            created_at: chrono::Utc::now(),
        })
    }
    
    pub async fn decrypt_private_key(&self, encrypted_data: &EncryptedData, password: &str) -> Result<Vec<u8>> {
        // Derive same key from password
        let salt = SaltString::generate(&mut ArgonRng);
        let argon2 = Argon2::default();
        
        let password_hash = argon2.hash_password(password.as_bytes(), &salt)?;
        let derived_key = self.extract_key_from_hash(&password_hash)?;
        
        let temp_key = Aes256Gcm::new_from_slice(&derived_key)?;
        let nonce = general_purpose::STANDARD.decode(&encrypted_data.nonce)?;
        let nonce = Nonce::from_slice(&nonce);
        
        let ciphertext = general_purpose::STANDARD.decode(&encrypted_data.ciphertext)?;
        let plaintext = temp_key.decrypt(nonce, ciphertext.as_slice())
            .map_err(|e| anyhow!("Private key decryption failed: {}", e))?;
        
        Ok(plaintext)
    }
    
    pub fn generate_ed25519_keypair(&self) -> Result<(String, String)> {
        let key_pair = Ed25519KeyPair::generate_pkcs8(&self.rng)?;
        let private_key = general_purpose::STANDARD.encode(key_pair.as_ref());
        let public_key = general_purpose::STANDARD.encode(key_pair.public_key().as_ref());
        
        Ok((private_key, public_key))
    }
    
    pub fn sign_message(&self, message: &[u8], private_key: &[u8]) -> Result<DigitalSignature> {
        let key_pair = Ed25519KeyPair::from_pkcs8(private_key)
            .map_err(|e| anyhow!("Failed to load private key: {}", e))?;
        
        let signature = key_pair.sign(&self.rng, message);
        let public_key = general_purpose::STANDARD.encode(key_pair.public_key().as_ref());
        
        // Calculate message hash
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(message);
        let message_hash = format!("{:x}", hasher.finalize());
        
        Ok(DigitalSignature {
            signature: general_purpose::STANDARD.encode(signature.as_ref()),
            public_key,
            algorithm: "ED25519".to_string(),
            timestamp: chrono::Utc::now(),
            message_hash,
        })
    }
    
    pub fn verify_signature(&self, message: &[u8], signature: &DigitalSignature) -> Result<bool> {
        let public_key_bytes = general_purpose::STANDARD.decode(&signature.public_key)?;
        let public_key = UnparsedPublicKey::new(&public_key_bytes);
        
        let signature_bytes = general_purpose::STANDARD.decode(&signature.signature)?;
        let signature = Signature::new(&signature_bytes);
        
        match public_key.verify(message, &signature) {
            Ok(()) => Ok(true),
            Err(_) => Ok(false),
        }
    }
    
    pub async fn create_new_key(&self) -> Result<String> {
        let key_id = Uuid::new_v4().to_string();
        let key = Self::generate_master_key()?;
        
        let expires_at = if self.config.key_rotation_hours > 0 {
            Some(chrono::Utc::now() + chrono::Duration::hours(self.config.key_rotation_hours as i64))
        } else {
            None
        };
        
        let encryption_key = EncryptionKey {
            id: key_id.clone(),
            key,
            algorithm: self.config.encryption_algorithm.clone(),
            created_at: chrono::Utc::now(),
            expires_at,
            is_active: true,
            usage_count: 0,
            max_uses: None,
        };
        
        let mut key_ring = self.key_ring.write().await;
        key_ring.insert(key_id.clone(), encryption_key);
        
        // Deactivate old keys if we have too many
        if key_ring.len() > self.config.max_keys_in_ring {
            self.rotate_keys(&mut key_ring).await?;
        }
        
        info!("Created new encryption key: {}", key_id);
        Ok(key_id)
    }
    
    async fn get_or_create_active_key(&self) -> Result<EncryptionKey> {
        let key_ring = self.key_ring.read().await;
        
        // Find active key
        for key in key_ring.values() {
            if key.is_active {
                // Check if key is expired
                if let Some(expires_at) = key.expires_at {
                    if chrono::Utc::now() > expires_at {
                        continue;
                    }
                }
                
                // Check usage limit
                if let Some(max_uses) = key.max_uses {
                    if key.usage_count >= max_uses {
                        continue;
                    }
                }
                
                return Ok(key.clone());
            }
        }
        
        // No active key found, create new one
        drop(key_ring);
        let key_id = self.create_new_key().await?;
        self.get_key_by_id(&key_id).await
    }
    
    async fn get_key_by_id(&self, key_id: &str) -> Result<EncryptionKey> {
        let key_ring = self.key_ring.read().await;
        
        key_ring.get(key_id)
            .cloned()
            .ok_or_else(|| anyhow!("Encryption key not found: {}", key_id))
    }
    
    async fn update_key_usage(&self, key_id: &str) -> Result<()> {
        let mut key_ring = self.key_ring.write().await;
        
        if let Some(key) = key_ring.get_mut(key_id) {
            key.usage_count += 1;
            
            // Check if key should be deactivated due to usage limit
            if let Some(max_uses) = key.max_uses {
                if key.usage_count >= max_uses {
                    key.is_active = false;
                    info!("Deactivated encryption key {} due to usage limit", key_id);
                }
            }
        }
        
        Ok(())
    }
    
    async fn rotate_keys(&self, key_ring: &mut HashMap<String, EncryptionKey>) -> Result<()> {
        let mut keys_to_deactivate = Vec::new();
        
        // Find oldest keys to deactivate
        let mut keys_by_creation: Vec<_> = key_ring.values().collect();
        keys_by_creation.sort_by_key(|k| &k.created_at);
        
        let excess_count = key_ring.len().saturating_sub(self.config.max_keys_in_ring);
        for key in keys_by_creation.iter().take(excess_count) {
            keys_to_deactivate.push(key.id.clone());
        }
        
        // Deactivate old keys
        for key_id in keys_to_deactivate {
            if let Some(key) = key_ring.get_mut(&key_id) {
                key.is_active = false;
                info!("Deactivated old encryption key: {}", key_id);
            }
        }
        
        Ok(())
    }
    
    fn extract_key_from_hash(&self, hash: &PasswordHash) -> Result<Vec<u8>> {
        // Extract the derived key from Argon2 hash
        // This is a simplified implementation - in practice, you'd want to use the hash directly
        let hash_str = hash.to_string();
        let parts: Vec<&str> = hash_str.split('$').collect();
        
        if parts.len() < 4 {
            return Err(anyhow!("Invalid password hash format"));
        }
        
        // Use the hash as key material (simplified)
        let key_material = hash_str.as_bytes();
        let mut key = vec![0u8; 32];
        
        // Derive 256-bit key from hash
        for (i, &byte) in key_material.iter().enumerate() {
            key[i % 32] ^= byte;
        }
        
        Ok(key)
    }
    
    pub async fn secure_delete(&self, data: &mut Vec<u8>) -> Result<()> {
        if self.config.secure_delete {
            // Overwrite data with random bytes
            let mut temp = vec![0u8; data.len()];
            self.rng.fill(&mut temp)?;
            data.copy_from_slice(&temp);
            
            // Overwrite with zeros
            for byte in data.iter_mut() {
                *byte = 0;
            }
        }
        
        Ok(())
    }
    
    pub async fn get_encryption_metrics(&self) -> EncryptionMetrics {
        let key_ring = self.key_ring.read().await;
        
        let active_keys = key_ring.values().filter(|k| k.is_active).count();
        let total_usage: u64 = key_ring.values().map(|k| k.usage_count).sum();
        let expired_keys = key_ring.values()
            .filter(|k| {
                if let Some(expires_at) = k.expires_at {
                    chrono::Utc::now() > expires_at
                } else {
                    false
                }
            })
            .count();
        
        EncryptionMetrics {
            total_keys: key_ring.len(),
            active_keys,
            expired_keys,
            total_usage,
            algorithm: self.config.encryption_algorithm.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptionMetrics {
    pub total_keys: usize,
    pub active_keys: usize,
    pub expired_keys: usize,
    pub total_usage: u64,
    pub algorithm: EncryptionAlgorithm,
}

impl Default for EncryptionConfig {
    fn default() -> Self {
        Self {
            key_rotation_hours: 24 * 7, // 1 week
            max_keys_in_ring: 5,
            encryption_algorithm: EncryptionAlgorithm::AES256_GCM,
            key_derivation_iterations: 100000,
            secure_delete: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[tokio::test]
    async fn test_encryption_decryption() {
        let config = EncryptionConfig::default();
        let encryption_service = EncryptionService::new(config).unwrap();
        
        let original_data = b"This is sensitive data that needs encryption";
        
        // Encrypt
        let encrypted = encryption_service.encrypt_data(original_data, None).await.unwrap();
        
        // Decrypt
        let decrypted = encryption_service.decrypt_data(&encrypted).await.unwrap();
        
        assert_eq!(original_data.to_vec(), decrypted);
    }
    
    #[tokio::test]
    async fn test_private_key_encryption() {
        let config = EncryptionConfig::default();
        let encryption_service = EncryptionService::new(config).unwrap();
        
        let private_key = b"super_secret_private_key_data";
        let password = "strong_password_123";
        
        // Encrypt
        let encrypted = encryption_service.encrypt_private_key(private_key, password).await.unwrap();
        
        // Decrypt
        let decrypted = encryption_service.decrypt_private_key(&encrypted, password).await.unwrap();
        
        assert_eq!(private_key.to_vec(), decrypted);
        
        // Wrong password should fail
        let result = encryption_service.decrypt_private_key(&encrypted, "wrong_password").await;
        assert!(result.is_err());
    }
    
    #[test]
    fn test_digital_signature() {
        let config = EncryptionConfig::default();
        let encryption_service = EncryptionService::new(config).unwrap();
        
        let message = b"Important message to sign";
        let (private_key, public_key) = encryption_service.generate_ed25519_keypair().unwrap();
        
        // Sign
        let signature = encryption_service.sign_message(message, private_key.as_bytes()).unwrap();
        
        // Verify
        let is_valid = encryption_service.verify_signature(message, &signature).unwrap();
        assert!(is_valid);
        
        // Verify with different message should fail
        let different_message = b"Different message";
        let is_valid = encryption_service.verify_signature(different_message, &signature).unwrap();
        assert!(!is_valid);
    }
    
    #[tokio::test]
    async fn test_key_rotation() {
        let mut config = EncryptionConfig::default();
        config.max_keys_in_ring = 2; // Small limit for testing
        
        let encryption_service = EncryptionService::new(config).unwrap();
        
        // Create multiple keys
        let key1 = encryption_service.create_new_key().await.unwrap();
        let key2 = encryption_service.create_new_key().await.unwrap();
        let key3 = encryption_service.create_new_key().await.unwrap(); // Should trigger rotation
        
        // Check that old keys are deactivated
        let key1_info = encryption_service.get_key_by_id(&key1).await.unwrap();
        let key2_info = encryption_service.get_key_by_id(&key2).await.unwrap();
        let key3_info = encryption_service.get_key_by_id(&key3).await.unwrap();
        
        assert!(!key1_info.is_active); // Should be deactivated due to rotation
        assert!(!key2_info.is_active); // Should be deactivated due to rotation
        assert!(key3_info.is_active);  // Should be active
    }
}
