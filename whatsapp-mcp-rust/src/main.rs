use clap::Parser;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod audio;
mod config;
mod error;
mod mcp;
mod whatsapp;

use audio::converter::AudioConverter;
use config::Config;
use error::Result;
use mcp::{server::McpServer, tools::McpTools};
use whatsapp::{client::WhatsAppGrpcClient, database::DatabaseClient};

#[tokio::main]
async fn main() -> Result<()> {
    let config = Config::parse();

    // Initialize logging
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| config.log_level.clone().into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Starting WhatsApp MCP Rust server");

    // Initialize database connection
    let database_url = format!("sqlite:{}", config.messages_db_path.to_string_lossy());
    let database = DatabaseClient::new(&database_url).await?;
    tracing::info!(
        "Connected to database at {}",
        config.messages_db_path.display()
    );

    // Initialize WhatsApp client connection (HTTP for now)
    let whatsapp_client = WhatsAppGrpcClient::new(&config.grpc_endpoint).await?;
    tracing::info!("Connected to WhatsApp service at {}", config.grpc_endpoint);

    // Initialize audio converter
    let audio_converter = AudioConverter::new()?;
    tracing::info!("Initialized audio converter (ffmpeg available)");

    // Create MCP tools with all components
    let tools = McpTools::new(database, whatsapp_client, audio_converter);

    // Create and start MCP server
    let mut server = McpServer::new(tools);
    tracing::info!("MCP server ready, listening on stdin");

    // Run the server (this will block until stdin closes)
    server.run().await?;

    tracing::info!("WhatsApp MCP server shutting down");
    Ok(())
}
