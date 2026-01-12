//! Application state management for the microsandbox server.
//!
//! This module handles:
//! - Global application state
//! - Configuration state management
//! - Thread-safe state sharing
//!
//! The module provides:
//! - Thread-safe application state container
//! - State initialization and access methods
//! - Configuration state management

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, RwLock};

use getset::Getters;

use crate::{
    ServerError, ServerResult,
    config::Config,
    port::{LOCALHOST_IP, PortManager},
};

//--------------------------------------------------------------------------------------------------
// Types
//--------------------------------------------------------------------------------------------------

/// Application state structure
#[derive(Clone, Getters)]
#[getset(get = "pub with_prefix")]
pub struct AppState {
    /// The application configuration
    config: Arc<Config>,

    /// The port manager for handling sandbox port assignments
    port_manager: Arc<RwLock<PortManager>>,

    /// Locks for namespace config file access to prevent race conditions
    /// during concurrent sandbox creation within the same namespace
    config_locks: Arc<RwLock<HashMap<String, Arc<Mutex<()>>>>>,
}

//--------------------------------------------------------------------------------------------------
// Methods
//--------------------------------------------------------------------------------------------------

impl AppState {
    /// Create a new application state instance
    pub fn new(config: Arc<Config>, port_manager: Arc<RwLock<PortManager>>) -> Self {
        Self {
            config,
            port_manager,
            config_locks: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Get or create a lock for a specific namespace's config file.
    ///
    /// This lock should be held during the entire read-modify-write cycle
    /// of the namespace's config file to prevent race conditions when
    /// multiple sandboxes are started concurrently in the same namespace.
    pub async fn get_config_lock(&self, namespace: &str) -> Arc<Mutex<()>> {
        // First, try to get an existing lock with a read lock
        {
            let locks = self.config_locks.read().await;
            if let Some(lock) = locks.get(namespace) {
                return Arc::clone(lock);
            }
        }

        // If no lock exists, acquire a write lock and create one
        let mut locks = self.config_locks.write().await;
        // Double-check in case another task created it while we were waiting
        locks
            .entry(namespace.to_string())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    /// Get a sandbox's portal URL
    ///
    /// Returns an error if no port is assigned for the given sandbox
    pub async fn get_portal_url_for_sandbox(
        &self,
        namespace: &str,
        sandbox_name: &str,
    ) -> ServerResult<String> {
        let port_manager = self.port_manager.read().await;
        let key = format!("{}/{}", namespace, sandbox_name);

        if let Some(port) = port_manager.get_port(&key) {
            Ok(format!("http://{}:{}", LOCALHOST_IP, port))
        } else {
            Err(ServerError::InternalError(format!(
                "No portal port assigned for sandbox {}",
                key
            )))
        }
    }
}
