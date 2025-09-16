use crate::whatsapp::database::{DatabaseClient, Message};

pub struct MessageFormatter {
    database: DatabaseClient,
}

impl MessageFormatter {
    pub fn new(database: DatabaseClient) -> Self {
        Self { database }
    }

    pub async fn format_message(&self, message: &Message, show_chat_info: bool) -> String {
        let mut output = String::new();

        // Exactly matching Python timestamp format and logic
        if show_chat_info {
            if let Some(chat_name) = &message.chat_name {
                output.push_str(&format!(
                    "[{}] Chat: {} ",
                    message.timestamp.format("%Y-%m-%d %H:%M:%S"),
                    chat_name
                ));
            } else {
                output.push_str(&format!(
                    "[{}] ",
                    message.timestamp.format("%Y-%m-%d %H:%M:%S")
                ));
            }
        } else {
            output.push_str(&format!(
                "[{}] ",
                message.timestamp.format("%Y-%m-%d %H:%M:%S")
            ));
        }

        // Content prefix for media - exactly matching Python logic
        let mut content_prefix = String::new();
        if let Some(media_type) = &message.media_type {
            content_prefix = format!(
                "[{} - Message ID: {} - Chat JID: {}] ",
                media_type, message.id, message.chat_jid
            );
        }

        // Sender name resolution - exactly matching Python logic
        let sender_name = if message.is_from_me {
            "Me".to_string()
        } else {
            // Handle potential database errors like Python does (logs error but continues)
            match self.database.get_sender_name(&message.sender).await {
                Ok(name) => name,
                Err(e) => {
                    tracing::warn!("Database error while getting sender name: {}", e);
                    message.sender.clone()
                }
            }
        };

        output.push_str(&format!(
            "From: {}: {}{}\n",
            sender_name, content_prefix, message.content
        ));

        output
    }

    pub async fn format_messages_list(&self, messages: &[Message], show_chat_info: bool) -> String {
        if messages.is_empty() {
            return "No messages to display.".to_string();
        }

        let mut output = String::new();
        for message in messages {
            output.push_str(&self.format_message(message, show_chat_info).await);
        }
        output
    }
}
