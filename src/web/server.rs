use axum::Router;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::signal;
use tracing::{info, warn, error};

use crate::application::di::DependencyContainer;
use crate::web::routes::create_app_router;

/// Server configuration
#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub shutdown_timeout: u64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "0.0.0.0".to_string(),
            port: 3000,
            shutdown_timeout: 30,
        }
    }
}

/// Web server
pub struct Server {
    config: ServerConfig,
    container: Arc<dyn DependencyContainer>,
}

impl Server {
    /// Create a new server instance
    pub fn new(config: ServerConfig, container: Arc<dyn DependencyContainer>) -> Self {
        Self { config, container }
    }

    /// Start the server
    pub async fn start(self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let addr = SocketAddr::new(
            self.config.host.parse()?,
            self.config.port,
        );

        info!("Starting server on {}", addr);

        // Create the application router
        let app = create_app_router(self.container);

        // Create TCP listener
        let listener = TcpListener::bind(addr).await?;
        
        info!("Server listening on {}", addr);
        info!("API documentation available at: http://{}/docs", addr);
        info!("Health check available at: http://{}/health", addr);

        // Start the server with graceful shutdown
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal(self.config.shutdown_timeout))
            .await?;

        info!("Server shutdown completed");
        Ok(())
    }

    /// Create a test server (doesn't bind to a port)
    #[cfg(test)]
    pub fn create_test_app(&self) -> Router {
        create_app_router(self.container.clone())
    }
}

/// Graceful shutdown signal handler
async fn shutdown_signal(timeout_seconds: u64) {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {
            info!("Received Ctrl+C, starting graceful shutdown...");
        }
        _ = terminate => {
            info!("Received terminate signal, starting graceful shutdown...");
        }
    }

    // Give some time for graceful shutdown
    info!("Waiting {} seconds for graceful shutdown...", timeout_seconds);
    tokio::time::sleep(tokio::time::Duration::from_secs(timeout_seconds)).await;
    warn!("Graceful shutdown timeout reached, forcing shutdown");
}

/// Builder for server configuration
pub struct ServerBuilder {
    config: ServerConfig,
}

impl ServerBuilder {
    /// Create a new server builder
    pub fn new() -> Self {
        Self {
            config: ServerConfig::default(),
        }
    }

    /// Set the host address
    pub fn host(mut self, host: impl Into<String>) -> Self {
        self.config.host = host.into();
        self
    }

    /// Set the port
    pub fn port(mut self, port: u16) -> Self {
        self.config.port = port;
        self
    }

    /// Set the shutdown timeout in seconds
    pub fn shutdown_timeout(mut self, timeout: u64) -> Self {
        self.config.shutdown_timeout = timeout;
        self
    }

    /// Build the server with the given dependency container
    pub fn build(self, container: Arc<dyn DependencyContainer>) -> Server {
        Server::new(self.config, container)
    }
}

impl Default for ServerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper function to create and start a server
pub async fn run_server(
    config: ServerConfig,
    container: Arc<dyn DependencyContainer>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let server = Server::new(config, container);
    server.start().await
}

/// Helper function to create a server with default configuration
pub async fn run_default_server(
    container: Arc<dyn DependencyContainer>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    run_server(ServerConfig::default(), container).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum_test::TestServer;
    use crate::application::di::MockDIContainer;
    use crate::application::tests::mocks::{
        MockSessionRepository, MockGarageRepository, MockRevenueRepository, MockExternalApiClient
    };

    async fn create_test_container() -> Arc<MockDIContainer> {
        let session_repo = Arc::new(MockSessionRepository::new());
        let garage_repo = Arc::new(MockGarageRepository::new());
        let revenue_repo = Arc::new(MockRevenueRepository::new());
        let api_client = Arc::new(MockExternalApiClient::new());

        Arc::new(MockDIContainer::new()
            .with_session_repository(session_repo)
            .with_garage_repository(garage_repo)
            .with_revenue_repository(revenue_repo)
            .with_external_api_client(api_client))
    }

    #[test]
    fn test_server_config_default() {
        let config = ServerConfig::default();
        assert_eq!(config.host, "0.0.0.0");
        assert_eq!(config.port, 3000);
        assert_eq!(config.shutdown_timeout, 30);
    }

    #[test]
    fn test_server_builder() {
        let config = ServerBuilder::new()
            .host("127.0.0.1")
            .port(8080)
            .shutdown_timeout(10)
            .config;
            
        assert_eq!(config.host, "127.0.0.1");
        assert_eq!(config.port, 8080);
        assert_eq!(config.shutdown_timeout, 10);
    }

    #[tokio::test]
    async fn test_server_creation() {
        let container = create_test_container().await;
        let config = ServerConfig::default();
        let server = Server::new(config.clone(), container);
        
        assert_eq!(server.config.host, config.host);
        assert_eq!(server.config.port, config.port);
    }
}