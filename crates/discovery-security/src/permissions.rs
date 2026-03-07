//! Per-origin permission management.
//!
//! Tracks which permissions have been granted or denied for each origin.
//! Permission prompts are shown by the UI layer; this module manages the persistent state.

use discovery_error::{DiscoveryError, Origin, SecurityError};
use discovery_ipc::PermissionType;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The result of a permission check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PermissionState {
    /// Permission has been explicitly granted by the user.
    Granted,
    /// Permission has been explicitly denied by the user.
    Denied,
    /// Permission has not been decided yet — a prompt is needed.
    Prompt,
}

/// Manages per-origin permission grants and denials.
#[derive(Debug, Clone)]
pub struct PermissionManager {
    /// Map from origin → permission type → state.
    grants: HashMap<String, HashMap<PermissionType, PermissionState>>,
}

impl PermissionManager {
    /// Create a new, empty permission manager.
    pub fn new() -> Self {
        Self {
            grants: HashMap::new(),
        }
    }

    /// Check the current permission state for a given origin and permission type.
    pub fn check(&self, origin: &Origin, permission: &PermissionType) -> PermissionState {
        let origin_key = origin.to_string_representation();
        self.grants
            .get(&origin_key)
            .and_then(|perms| perms.get(permission))
            .copied()
            .unwrap_or(PermissionState::Prompt)
    }

    /// Grant a permission for an origin.
    pub fn grant(&mut self, origin: &Origin, permission: PermissionType) {
        let origin_key = origin.to_string_representation();
        tracing::info!(
            "Permission granted: {} for {}",
            permission,
            origin_key
        );
        self.grants
            .entry(origin_key)
            .or_default()
            .insert(permission, PermissionState::Granted);
    }

    /// Deny a permission for an origin.
    pub fn deny(&mut self, origin: &Origin, permission: PermissionType) {
        let origin_key = origin.to_string_representation();
        tracing::info!(
            "Permission denied: {} for {}",
            permission,
            origin_key
        );
        self.grants
            .entry(origin_key)
            .or_default()
            .insert(permission, PermissionState::Denied);
    }

    /// Revoke all permissions for an origin (reset to Prompt).
    pub fn revoke_all(&mut self, origin: &Origin) {
        let origin_key = origin.to_string_representation();
        self.grants.remove(&origin_key);
        tracing::info!("All permissions revoked for {}", origin_key);
    }

    /// Revoke a specific permission for an origin.
    pub fn revoke(&mut self, origin: &Origin, permission: &PermissionType) {
        let origin_key = origin.to_string_representation();
        if let Some(perms) = self.grants.get_mut(&origin_key) {
            perms.remove(permission);
        }
    }

    /// Get all permission states for an origin.
    pub fn get_origin_permissions(
        &self,
        origin: &Origin,
    ) -> HashMap<PermissionType, PermissionState> {
        let origin_key = origin.to_string_representation();
        self.grants.get(&origin_key).cloned().unwrap_or_default()
    }

    /// Require a permission, returning an error if denied or not yet granted.
    pub fn require(
        &self,
        origin: &Origin,
        permission: &PermissionType,
    ) -> Result<(), DiscoveryError> {
        match self.check(origin, permission) {
            PermissionState::Granted => Ok(()),
            PermissionState::Denied | PermissionState::Prompt => {
                Err(DiscoveryError::Security(SecurityError::PermissionDenied {
                    permission: permission.to_string(),
                    origin: origin.to_string_representation(),
                }))
            }
        }
    }
}

impl Default for PermissionManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_origin() -> Origin {
        Origin {
            scheme: "https".into(),
            host: "example.com".into(),
            port: 443,
        }
    }

    #[test]
    fn test_default_is_prompt() {
        let mgr = PermissionManager::new();
        assert_eq!(
            mgr.check(&test_origin(), &PermissionType::Clipboard),
            PermissionState::Prompt
        );
    }

    #[test]
    fn test_grant_and_check() {
        let mut mgr = PermissionManager::new();
        mgr.grant(&test_origin(), PermissionType::Clipboard);
        assert_eq!(
            mgr.check(&test_origin(), &PermissionType::Clipboard),
            PermissionState::Granted
        );
    }

    #[test]
    fn test_deny_and_check() {
        let mut mgr = PermissionManager::new();
        mgr.deny(&test_origin(), PermissionType::Geolocation);
        assert_eq!(
            mgr.check(&test_origin(), &PermissionType::Geolocation),
            PermissionState::Denied
        );
    }

    #[test]
    fn test_revoke_all() {
        let mut mgr = PermissionManager::new();
        mgr.grant(&test_origin(), PermissionType::Clipboard);
        mgr.grant(&test_origin(), PermissionType::Notifications);
        mgr.revoke_all(&test_origin());
        assert_eq!(
            mgr.check(&test_origin(), &PermissionType::Clipboard),
            PermissionState::Prompt
        );
    }

    #[test]
    fn test_require_granted() {
        let mut mgr = PermissionManager::new();
        mgr.grant(&test_origin(), PermissionType::Storage);
        assert!(mgr.require(&test_origin(), &PermissionType::Storage).is_ok());
    }

    #[test]
    fn test_require_denied() {
        let mgr = PermissionManager::new();
        assert!(mgr
            .require(&test_origin(), &PermissionType::Camera)
            .is_err());
    }
}
