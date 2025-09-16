use serde_json::{json, Value};
use crate::whatsapp::{database::*, formatting::MessageFormatter, client::WhatsAppGrpcClient};
use crate::audio::converter::AudioConverter;
use crate::error::Result;

pub struct McpTools {
    database: DatabaseClient,
    formatter: MessageFormatter,
    whatsapp_client: WhatsAppGrpcClient,
    audio_converter: AudioConverter,
}

impl McpTools {
    pub fn new(
        database: DatabaseClient,
        whatsapp_client: WhatsAppGrpcClient,
        audio_converter: AudioConverter,
    ) -> Self {
        let formatter = MessageFormatter::new(database.clone());
        Self {
            database,
            formatter,
            whatsapp_client,
            audio_converter,
        }
    }

    // Tool 1: search_contacts - exactly matching Python
    pub async fn search_contacts(&self, query: &str) -> Result<Value> {
        let contacts = self.database.search_contacts(query).await?;
        Ok(json!(contacts))
    }

    // Tool 2: list_messages - exactly matching Python behavior
    pub async fn list_messages(&mut self, params: ListMessagesParams) -> Result<Value> {
        let messages = self.database.list_messages(params.clone()).await?;

        if params.include_context && !messages.is_empty() {
            // Add context for each message - exactly matching Python logic
            let mut messages_with_context = Vec::new();
            for msg in messages {
                if let Some(context) = self.database.get_message_context(&msg.id, params.context_before, params.context_after).await? {
                    messages_with_context.extend(context.before_messages);
                    messages_with_context.push(context.target_message);
                    messages_with_context.extend(context.after_messages);
                }
            }
            let formatted = self.formatter.format_messages_list(&messages_with_context, true).await;
            Ok(json!(formatted))
        } else {
            // Format and display messages without context - exactly matching Python logic
            let formatted = self.formatter.format_messages_list(&messages, true).await;
            Ok(json!(formatted))
        }
    }

    // Tool 3: list_chats - exactly matching Python
    pub async fn list_chats(&self, query: Option<&str>, limit: i32, page: i32, include_last_message: bool, sort_by: &str) -> Result<Value> {
        let chats = self.database.list_chats(query, limit, page, include_last_message, sort_by).await?;
        Ok(json!(chats))
    }

    // Tool 4: get_chat - exactly matching Python
    pub async fn get_chat(&self, chat_jid: &str, include_last_message: bool) -> Result<Value> {
        let chat = self.database.get_chat(chat_jid, include_last_message).await?;
        Ok(json!(chat))
    }

    // Tool 5: get_direct_chat_by_contact - exactly matching Python
    pub async fn get_direct_chat_by_contact(&self, sender_phone_number: &str) -> Result<Value> {
        let chat = self.database.get_direct_chat_by_contact(sender_phone_number).await?;
        Ok(json!(chat))
    }

    // Tool 6: get_contact_chats - exactly matching Python
    pub async fn get_contact_chats(&self, jid: &str, limit: i32, page: i32) -> Result<Value> {
        let chats = self.database.get_contact_chats(jid, limit, page).await?;
        Ok(json!(chats))
    }

    // Tool 7: get_last_interaction - exactly matching Python (returns formatted string)
    pub async fn get_last_interaction(&self, jid: &str) -> Result<Value> {
        if let Some(message) = self.database.get_last_interaction(jid).await? {
            let formatted = self.formatter.format_message(&message, true).await;
            Ok(json!(formatted))
        } else {
            Ok(json!(null))
        }
    }

    // Tool 8: get_message_context - exactly matching Python
    pub async fn get_message_context(&self, message_id: &str, before: i32, after: i32) -> Result<Value> {
        if let Some(context) = self.database.get_message_context(message_id, before, after).await? {
            // Return the same structure as Python would
            Ok(json!(context))
        } else {
            Ok(json!(null))
        }
    }

    // Tool 9: send_message - exactly matching Python behavior and return type
    pub async fn send_message(&mut self, recipient: &str, message: &str) -> Result<Value> {
        // Validate input - exactly matching Python logic
        if recipient.is_empty() {
            return Ok(json!({
                "success": false,
                "message": "Recipient must be provided"
            }));
        }

        let (success, status_message) = self.whatsapp_client.send_message(recipient, message).await?;
        Ok(json!({
            "success": success,
            "message": status_message
        }))
    }

    // Tool 10: send_file - exactly matching Python behavior and return type
    pub async fn send_file(&mut self, recipient: &str, media_path: &str) -> Result<Value> {
        let (success, status_message) = self.whatsapp_client.send_file(recipient, media_path).await?;
        Ok(json!({
            "success": success,
            "message": status_message
        }))
    }

    // Tool 11: send_audio_message - exactly matching Python behavior including audio conversion
    pub async fn send_audio_message(&mut self, recipient: &str, media_path: &str) -> Result<Value> {
        // Validate input - Python does this in the client, we do it here
        if recipient.is_empty() {
            return Ok(json!({
                "success": false,
                "message": "Recipient must be provided"
            }));
        }

        if media_path.is_empty() {
            return Ok(json!({
                "success": false,
                "message": "Media path must be provided"
            }));
        }

        if !std::path::Path::new(media_path).exists() {
            return Ok(json!({
                "success": false,
                "message": format!("Media file not found: {}", media_path)
            }));
        }

        let final_path = if !media_path.ends_with(".ogg") {
            // Convert to opus ogg - exactly matching Python logic
            match self.audio_converter.convert_to_opus_ogg_default(media_path) {
                Ok(path) => path,
                Err(e) => return Ok(json!({
                    "success": false,
                    "message": format!("Error converting file to opus ogg. You likely need to install ffmpeg: {}", e)
                }))
            }
        } else {
            media_path.to_string()
        };

        let (success, status_message) = self.whatsapp_client.send_audio(recipient, &final_path).await?;
        Ok(json!({
            "success": success,
            "message": status_message
        }))
    }

    // Tool 12: download_media - exactly matching Python behavior and return type
    pub async fn download_media(&mut self, message_id: &str, chat_jid: &str) -> Result<Value> {
        if let Some(file_path) = self.whatsapp_client.download_media(message_id, chat_jid).await? {
            Ok(json!({
                "success": true,
                "message": "Media downloaded successfully",
                "file_path": file_path
            }))
        } else {
            Ok(json!({
                "success": false,
                "message": "Failed to download media"
            }))
        }
    }
}
