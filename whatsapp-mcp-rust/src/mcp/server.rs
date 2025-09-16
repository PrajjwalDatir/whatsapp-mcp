use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use crate::mcp::tools::McpTools;
use crate::whatsapp::database::ListMessagesParams;
use crate::error::Result;

pub struct McpServer {
    tools: McpTools,
}

impl McpServer {
    pub fn new(tools: McpTools) -> Self {
        Self { tools }
    }

    pub async fn run(&mut self) -> Result<()> {
        let stdin = tokio::io::stdin();
        let mut reader = BufReader::new(stdin);
        let mut stdout = tokio::io::stdout();

        let mut line = String::new();
        while reader.read_line(&mut line).await? > 0 {
            if let Ok(request) = serde_json::from_str::<Value>(&line) {
                let response = self.handle_request(request).await?;
                let response_json = serde_json::to_string(&response)?;
                stdout.write_all(response_json.as_bytes()).await?;
                stdout.write_all(b"\n").await?;
                stdout.flush().await?;
            }
            line.clear();
        }

        Ok(())
    }

    async fn handle_request(&mut self, request: Value) -> Result<Value> {
        let method = request["method"].as_str().unwrap_or("");

        match method {
            "tools/list" => Ok(self.list_tools()),
            "tools/call" => self.call_tool(request).await,
            _ => Ok(json!({"error": "Unknown method"})),
        }
    }

    fn list_tools(&self) -> Value {
        json!({
            "tools": [
                {
                    "name": "search_contacts",
                    "description": "Search WhatsApp contacts by name or phone number",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "query": {"type": "string", "description": "Search term to match against contact names or phone numbers"}
                        },
                        "required": ["query"]
                    }
                },
                {
                    "name": "list_messages",
                    "description": "Get WhatsApp messages matching specified criteria with optional context",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "after": {"type": "string", "description": "Optional ISO-8601 formatted string to only return messages after this date"},
                            "before": {"type": "string", "description": "Optional ISO-8601 formatted string to only return messages before this date"},
                            "sender_phone_number": {"type": "string", "description": "Optional phone number to filter messages by sender"},
                            "chat_jid": {"type": "string", "description": "Optional chat JID to filter messages by chat"},
                            "query": {"type": "string", "description": "Optional search term to filter messages by content"},
                            "limit": {"type": "integer", "default": 20, "description": "Maximum number of messages to return (default 20)"},
                            "page": {"type": "integer", "default": 0, "description": "Page number for pagination (default 0)"},
                            "include_context": {"type": "boolean", "default": true, "description": "Whether to include messages before and after matches (default True)"},
                            "context_before": {"type": "integer", "default": 1, "description": "Number of messages to include before each match (default 1)"},
                            "context_after": {"type": "integer", "default": 1, "description": "Number of messages to include after each match (default 1)"}
                        }
                    }
                },
                {
                    "name": "list_chats",
                    "description": "Get WhatsApp chats matching specified criteria",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "query": {"type": "string", "description": "Optional search term to filter chats by name or JID"},
                            "limit": {"type": "integer", "default": 20, "description": "Maximum number of chats to return (default 20)"},
                            "page": {"type": "integer", "default": 0, "description": "Page number for pagination (default 0)"},
                            "include_last_message": {"type": "boolean", "default": true, "description": "Whether to include the last message in each chat (default True)"},
                            "sort_by": {"type": "string", "default": "last_active", "description": "Field to sort results by, either 'last_active' or 'name' (default 'last_active')"}
                        }
                    }
                },
                {
                    "name": "get_chat",
                    "description": "Get WhatsApp chat metadata by JID",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "chat_jid": {"type": "string", "description": "The JID of the chat to retrieve"},
                            "include_last_message": {"type": "boolean", "default": true, "description": "Whether to include the last message (default True)"}
                        },
                        "required": ["chat_jid"]
                    }
                },
                {
                    "name": "get_direct_chat_by_contact",
                    "description": "Get WhatsApp chat metadata by sender phone number",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "sender_phone_number": {"type": "string", "description": "The phone number to search for"}
                        },
                        "required": ["sender_phone_number"]
                    }
                },
                {
                    "name": "get_contact_chats",
                    "description": "Get all WhatsApp chats involving the contact",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "jid": {"type": "string", "description": "The contact's JID to search for"},
                            "limit": {"type": "integer", "default": 20, "description": "Maximum number of chats to return (default 20)"},
                            "page": {"type": "integer", "default": 0, "description": "Page number for pagination (default 0)"}
                        },
                        "required": ["jid"]
                    }
                },
                {
                    "name": "get_last_interaction",
                    "description": "Get most recent WhatsApp message involving the contact",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "jid": {"type": "string", "description": "The JID of the contact to search for"}
                        },
                        "required": ["jid"]
                    }
                },
                {
                    "name": "get_message_context",
                    "description": "Get context around a specific WhatsApp message",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "message_id": {"type": "string", "description": "The ID of the message to get context for"},
                            "before": {"type": "integer", "default": 5, "description": "Number of messages to include before the target message (default 5)"},
                            "after": {"type": "integer", "default": 5, "description": "Number of messages to include after the target message (default 5)"}
                        },
                        "required": ["message_id"]
                    }
                },
                {
                    "name": "send_message",
                    "description": "Send a WhatsApp message to a person or group. For group chats use the JID",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "recipient": {"type": "string", "description": "The recipient - either a phone number with country code but no + or other symbols, or a JID (e.g., \"123456789@s.whatsapp.net\" or a group JID like \"123456789@g.us\")"},
                            "message": {"type": "string", "description": "The message text to send"}
                        },
                        "required": ["recipient", "message"]
                    }
                },
                {
                    "name": "send_file",
                    "description": "Send a file such as a picture, raw audio, video or document via WhatsApp to the specified recipient. For group messages use the JID",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "recipient": {"type": "string", "description": "The recipient - either a phone number with country code but no + or other symbols, or a JID (e.g., \"123456789@s.whatsapp.net\" or a group JID like \"123456789@g.us\")"},
                            "media_path": {"type": "string", "description": "The absolute path to the media file to send (image, video, document)"}
                        },
                        "required": ["recipient", "media_path"]
                    }
                },
                {
                    "name": "send_audio_message",
                    "description": "Send any audio file as a WhatsApp audio message to the specified recipient. For group messages use the JID. If it errors due to ffmpeg not being installed, use send_file instead",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "recipient": {"type": "string", "description": "The recipient - either a phone number with country code but no + or other symbols, or a JID (e.g., \"123456789@s.whatsapp.net\" or a group JID like \"123456789@g.us\")"},
                            "media_path": {"type": "string", "description": "The absolute path to the audio file to send (will be converted to Opus .ogg if it's not a .ogg file)"}
                        },
                        "required": ["recipient", "media_path"]
                    }
                },
                {
                    "name": "download_media",
                    "description": "Download media from a WhatsApp message and get the local file path",
                    "inputSchema": {
                        "type": "object",
                        "properties": {
                            "message_id": {"type": "string", "description": "The ID of the message containing the media"},
                            "chat_jid": {"type": "string", "description": "The JID of the chat containing the message"}
                        },
                        "required": ["message_id", "chat_jid"]
                    }
                }
            ]
        })
    }

    async fn call_tool(&mut self, request: Value) -> Result<Value> {
        let tool_name = request["params"]["name"].as_str().unwrap_or("");
        let arguments = &request["params"]["arguments"];

        let result = match tool_name {
            "search_contacts" => {
                let query = arguments["query"].as_str().unwrap_or("");
                self.tools.search_contacts(query).await?
            },
            "list_messages" => {
                let params = ListMessagesParams {
                    after: arguments["after"].as_str().map(String::from),
                    before: arguments["before"].as_str().map(String::from),
                    sender_phone_number: arguments["sender_phone_number"].as_str().map(String::from),
                    chat_jid: arguments["chat_jid"].as_str().map(String::from),
                    query: arguments["query"].as_str().map(String::from),
                    limit: arguments["limit"].as_i64().unwrap_or(20) as i32,
                    page: arguments["page"].as_i64().unwrap_or(0) as i32,
                    include_context: arguments["include_context"].as_bool().unwrap_or(true),
                    context_before: arguments["context_before"].as_i64().unwrap_or(1) as i32,
                    context_after: arguments["context_after"].as_i64().unwrap_or(1) as i32,
                };
                self.tools.list_messages(params).await?
            },
            "list_chats" => {
                let query = arguments["query"].as_str();
                let limit = arguments["limit"].as_i64().unwrap_or(20) as i32;
                let page = arguments["page"].as_i64().unwrap_or(0) as i32;
                let include_last_message = arguments["include_last_message"].as_bool().unwrap_or(true);
                let sort_by = arguments["sort_by"].as_str().unwrap_or("last_active");
                self.tools.list_chats(query, limit, page, include_last_message, sort_by).await?
            },
            "get_chat" => {
                let chat_jid = arguments["chat_jid"].as_str().unwrap_or("");
                let include_last_message = arguments["include_last_message"].as_bool().unwrap_or(true);
                self.tools.get_chat(chat_jid, include_last_message).await?
            },
            "get_direct_chat_by_contact" => {
                let sender_phone_number = arguments["sender_phone_number"].as_str().unwrap_or("");
                self.tools.get_direct_chat_by_contact(sender_phone_number).await?
            },
            "get_contact_chats" => {
                let jid = arguments["jid"].as_str().unwrap_or("");
                let limit = arguments["limit"].as_i64().unwrap_or(20) as i32;
                let page = arguments["page"].as_i64().unwrap_or(0) as i32;
                self.tools.get_contact_chats(jid, limit, page).await?
            },
            "get_last_interaction" => {
                let jid = arguments["jid"].as_str().unwrap_or("");
                self.tools.get_last_interaction(jid).await?
            },
            "get_message_context" => {
                let message_id = arguments["message_id"].as_str().unwrap_or("");
                let before = arguments["before"].as_i64().unwrap_or(5) as i32;
                let after = arguments["after"].as_i64().unwrap_or(5) as i32;
                self.tools.get_message_context(message_id, before, after).await?
            },
            "send_message" => {
                let recipient = arguments["recipient"].as_str().unwrap_or("");
                let message = arguments["message"].as_str().unwrap_or("");
                self.tools.send_message(recipient, message).await?
            },
            "send_file" => {
                let recipient = arguments["recipient"].as_str().unwrap_or("");
                let media_path = arguments["media_path"].as_str().unwrap_or("");
                self.tools.send_file(recipient, media_path).await?
            },
            "send_audio_message" => {
                let recipient = arguments["recipient"].as_str().unwrap_or("");
                let media_path = arguments["media_path"].as_str().unwrap_or("");
                self.tools.send_audio_message(recipient, media_path).await?
            },
            "download_media" => {
                let message_id = arguments["message_id"].as_str().unwrap_or("");
                let chat_jid = arguments["chat_jid"].as_str().unwrap_or("");
                self.tools.download_media(message_id, chat_jid).await?
            },
            _ => json!({"error": "Unknown tool"}),
        };

        Ok(json!({
            "content": [{"type": "text", "text": result.to_string()}]
        }))
    }
}
