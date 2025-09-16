use crate::error::Result;

// Simplified client that uses HTTP instead of gRPC for now (to avoid protoc dependency)
// This matches the Python HTTP client exactly
pub struct WhatsAppGrpcClient {
    base_url: String,
    client: reqwest::Client,
}

impl WhatsAppGrpcClient {
    pub async fn new(endpoint: &str) -> Result<Self> {
        // Convert gRPC endpoint to HTTP endpoint
        let base_url = endpoint.replace("http://localhost:9090", "http://localhost:8080/api");

        let client = reqwest::Client::new();
        Ok(Self { base_url, client })
    }

    // Exactly matching Python send_message interface and behavior
    pub async fn send_message(&mut self, recipient: &str, message: &str) -> Result<(bool, String)> {
        // Validate input - exactly matching Python logic
        if recipient.is_empty() {
            return Ok((false, "Recipient must be provided".to_string()));
        }

        let url = format!("{}/send", self.base_url);
        let payload = serde_json::json!({
            "recipient": recipient,
            "message": message,
        });

        match self.client.post(&url).json(&payload).send().await {
            Ok(response) => {
                if response.status().is_success() {
                    match response.json::<serde_json::Value>().await {
                        Ok(result) => {
                            let success = result
                                .get("success")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let message = result
                                .get("message")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Unknown response")
                                .to_string();
                            Ok((success, message))
                        }
                        Err(_) => Ok((false, "Error parsing response".to_string())),
                    }
                } else {
                    Ok((
                        false,
                        format!(
                            "Error: HTTP {} - {}",
                            response.status(),
                            response.text().await.unwrap_or_default()
                        ),
                    ))
                }
            }
            Err(e) => Ok((false, format!("Request error: {}", e))),
        }
    }

    // Exactly matching Python send_file interface and behavior
    pub async fn send_file(&mut self, recipient: &str, media_path: &str) -> Result<(bool, String)> {
        // Validate input - exactly matching Python logic
        if recipient.is_empty() {
            return Ok((false, "Recipient must be provided".to_string()));
        }

        if media_path.is_empty() {
            return Ok((false, "Media path must be provided".to_string()));
        }

        if !std::path::Path::new(media_path).exists() {
            return Ok((false, format!("Media file not found: {}", media_path)));
        }

        let url = format!("{}/send", self.base_url);
        let payload = serde_json::json!({
            "recipient": recipient,
            "media_path": media_path,
        });

        match self.client.post(&url).json(&payload).send().await {
            Ok(response) => {
                if response.status().is_success() {
                    match response.json::<serde_json::Value>().await {
                        Ok(result) => {
                            let success = result
                                .get("success")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            let message = result
                                .get("message")
                                .and_then(|v| v.as_str())
                                .unwrap_or("Unknown response")
                                .to_string();
                            Ok((success, message))
                        }
                        Err(_) => Ok((false, "Error parsing response".to_string())),
                    }
                } else {
                    Ok((
                        false,
                        format!(
                            "Error: HTTP {} - {}",
                            response.status(),
                            response.text().await.unwrap_or_default()
                        ),
                    ))
                }
            }
            Err(e) => Ok((false, format!("Request error: {}", e))),
        }
    }

    // Exactly matching Python send_audio_message interface and behavior
    pub async fn send_audio(
        &mut self,
        recipient: &str,
        audio_path: &str,
    ) -> Result<(bool, String)> {
        // For audio, we use the same send endpoint with media_path
        self.send_file(recipient, audio_path).await
    }

    // Exactly matching Python download_media interface and behavior
    pub async fn download_media(
        &mut self,
        message_id: &str,
        chat_jid: &str,
    ) -> Result<Option<String>> {
        let url = format!("{}/download", self.base_url);
        let payload = serde_json::json!({
            "message_id": message_id,
            "chat_jid": chat_jid,
        });

        match self.client.post(&url).json(&payload).send().await {
            Ok(response) => {
                if response.status().is_success() {
                    match response.json::<serde_json::Value>().await {
                        Ok(result) => {
                            if result
                                .get("success")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false)
                            {
                                let path = result
                                    .get("path")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.to_string());
                                if let Some(p) = &path {
                                    tracing::info!("Media downloaded successfully: {}", p);
                                }
                                Ok(path)
                            } else {
                                let msg = result
                                    .get("message")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("Unknown error");
                                tracing::warn!("Download failed: {}", msg);
                                Ok(None)
                            }
                        }
                        Err(_) => {
                            tracing::error!("Error parsing response");
                            Ok(None)
                        }
                    }
                } else {
                    tracing::error!(
                        "Error: HTTP {} - {}",
                        response.status(),
                        response.text().await.unwrap_or_default()
                    );
                    Ok(None)
                }
            }
            Err(e) => {
                tracing::error!("Request error: {}", e);
                Ok(None)
            }
        }
    }
}
