use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug, Clone)]
#[command(author, version, about, long_about = None)]
pub struct Config {
    /// gRPC server address for WhatsApp bridge
    #[arg(long, default_value = "http://localhost:9090")]
    pub grpc_endpoint: String,

    /// Path to messages database
    #[arg(long, default_value = "../whatsapp-bridge/store/messages.db")]
    pub messages_db_path: PathBuf,

    /// Log level (trace, debug, info, warn, error)
    #[arg(long, default_value = "info")]
    pub log_level: String,

    /// Enable gRPC event streaming
    #[arg(long, default_value_t = true)]
    pub enable_streaming: bool,
}
