use crate::error::{Result, WhatsAppMcpError};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contact {
    pub phone_number: String,
    pub name: Option<String>,
    pub jid: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub timestamp: DateTime<Utc>,
    pub sender: String,
    pub content: String,
    pub is_from_me: bool,
    pub chat_jid: String,
    pub id: String,
    pub chat_name: Option<String>,
    pub media_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chat {
    pub jid: String,
    pub name: Option<String>,
    pub last_message_time: Option<DateTime<Utc>>,
    pub last_message: Option<String>,
    pub last_sender: Option<String>,
    pub last_is_from_me: Option<bool>,
    pub is_group: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageContext {
    pub target_message: Message,
    pub before_messages: Vec<Message>,
    pub after_messages: Vec<Message>,
}

#[derive(Debug, Clone, Default)]
pub struct ListMessagesParams {
    pub after: Option<String>,
    pub before: Option<String>,
    pub sender_phone_number: Option<String>,
    pub chat_jid: Option<String>,
    pub query: Option<String>,
    pub limit: i32,
    pub page: i32,
    pub include_context: bool,
    pub context_before: i32,
    pub context_after: i32,
}

#[derive(Clone)]
pub struct DatabaseClient {
    pool: SqlitePool,
}

impl DatabaseClient {
    pub async fn new(database_url: &str) -> Result<Self> {
        let pool = SqlitePool::connect(database_url).await?;
        Ok(Self { pool })
    }

    pub async fn search_contacts(&self, query: &str) -> Result<Vec<Contact>> {
        let search_pattern = format!("%{}%", query);

        let rows = sqlx::query(
            r#"
            SELECT DISTINCT jid, name
            FROM chats
            WHERE (LOWER(name) LIKE LOWER(?) OR LOWER(jid) LIKE LOWER(?))
            AND jid NOT LIKE '%@g.us'
            ORDER BY name, jid
            LIMIT 50
            "#,
        )
        .bind(&search_pattern)
        .bind(&search_pattern)
        .fetch_all(&self.pool)
        .await?;

        let mut contacts = Vec::new();
        for row in rows {
            let jid: String = row.get("jid");
            let phone_number = jid.split('@').next().unwrap_or("").to_string();
            contacts.push(Contact {
                phone_number,
                name: row.get("name"),
                jid,
            });
        }

        Ok(contacts)
    }

    pub async fn list_messages(&self, params: ListMessagesParams) -> Result<Vec<Message>> {
        // Build query dynamically but bind properly - matching Python logic exactly
        let mut query = String::from(
            r#"
            SELECT messages.timestamp, messages.sender, chats.name, messages.content,
                   messages.is_from_me, chats.jid, messages.id, messages.media_type
            FROM messages
            JOIN chats ON messages.chat_jid = chats.jid
            "#,
        );

        let mut where_clauses = Vec::new();

        // Validate dates first if provided - exactly matching Python validation
        if let Some(after) = &params.after {
            DateTime::parse_from_rfc3339(after).map_err(|_| {
                WhatsAppMcpError::InvalidInput(format!(
                    "Invalid date format for 'after': {}. Please use ISO-8601 format.",
                    after
                ))
            })?;
            where_clauses.push("messages.timestamp > ?");
        }

        if let Some(before) = &params.before {
            DateTime::parse_from_rfc3339(before).map_err(|_| {
                WhatsAppMcpError::InvalidInput(format!(
                    "Invalid date format for 'before': {}. Please use ISO-8601 format.",
                    before
                ))
            })?;
            where_clauses.push("messages.timestamp < ?");
        }

        if params.sender_phone_number.is_some() {
            where_clauses.push("messages.sender = ?");
        }

        if params.chat_jid.is_some() {
            where_clauses.push("messages.chat_jid = ?");
        }

        if params.query.is_some() {
            where_clauses.push("LOWER(messages.content) LIKE LOWER(?)");
        }

        if !where_clauses.is_empty() {
            query.push_str(" WHERE ");
            query.push_str(&where_clauses.join(" AND "));
        }

        // Add pagination - exactly matching Python logic
        let offset = params.page * params.limit;
        query.push_str(" ORDER BY messages.timestamp DESC LIMIT ? OFFSET ?");

        // Build query with proper parameter binding
        let mut sql_query = sqlx::query(&query);

        // Bind parameters in the same order as where_clauses
        if let Some(after) = &params.after {
            sql_query = sql_query.bind(after);
        }
        if let Some(before) = &params.before {
            sql_query = sql_query.bind(before);
        }
        if let Some(sender) = &params.sender_phone_number {
            sql_query = sql_query.bind(sender);
        }
        if let Some(chat_jid) = &params.chat_jid {
            sql_query = sql_query.bind(chat_jid);
        }
        if let Some(search_query) = &params.query {
            let search_pattern = format!("%{}%", search_query);
            sql_query = sql_query.bind(search_pattern);
        }

        sql_query = sql_query.bind(params.limit).bind(offset);

        let rows = sql_query.fetch_all(&self.pool).await?;

        let mut messages = Vec::new();
        for row in rows {
            let timestamp_str: String = row.get("timestamp");
            let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|e| WhatsAppMcpError::InvalidInput(format!("Invalid timestamp: {}", e)))?
                .with_timezone(&Utc);

            messages.push(Message {
                timestamp,
                sender: row.get("sender"),
                content: row.get("content"),
                is_from_me: row.get("is_from_me"),
                chat_jid: row.get("jid"),
                id: row.get("id"),
                chat_name: row.get("name"),
                media_type: row.get("media_type"),
            });
        }

        Ok(messages)
    }

    pub async fn list_chats(
        &self,
        query: Option<&str>,
        limit: i32,
        page: i32,
        include_last_message: bool,
        sort_by: &str,
    ) -> Result<Vec<Chat>> {
        let mut sql = String::from(
            r#"
            SELECT chats.jid, chats.name, chats.last_message_time,
                   messages.content as last_message, messages.sender as last_sender,
                   messages.is_from_me as last_is_from_me
            FROM chats
            "#,
        );

        if include_last_message {
            sql.push_str(
                r#"
                LEFT JOIN messages ON chats.jid = messages.chat_jid
                AND chats.last_message_time = messages.timestamp
                "#,
            );
        }

        // Build SQL and parameters separately to avoid borrow issues
        let order_by = match sort_by {
            "name" => "chats.name",
            _ => "chats.last_message_time DESC",
        };

        let offset = page * limit;

        // Prepare search pattern outside of query building if needed
        let search_pattern = query.map(|q| format!("%{}%", q));

        // Build final SQL based on whether we have a search query
        if search_pattern.is_some() {
            sql.push_str(" WHERE (LOWER(chats.name) LIKE LOWER(?) OR chats.jid LIKE ?)");
        }
        sql.push_str(&format!(" ORDER BY {} LIMIT ? OFFSET ?", order_by));

        // Create query and bind parameters
        let sql_query = match &search_pattern {
            Some(pattern) => sqlx::query(&sql)
                .bind(pattern)
                .bind(pattern)
                .bind(limit)
                .bind(offset),
            None => sqlx::query(&sql).bind(limit).bind(offset),
        };

        let rows = sql_query.fetch_all(&self.pool).await?;

        let mut chats = Vec::new();
        for row in rows {
            let jid: String = row.get("jid");
            let last_message_time_str: Option<String> = row.get("last_message_time");
            let last_message_time = last_message_time_str
                .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            chats.push(Chat {
                jid: jid.clone(),
                name: row.get("name"),
                last_message_time,
                last_message: row.get("last_message"),
                last_sender: row.get("last_sender"),
                last_is_from_me: row.get("last_is_from_me"),
                is_group: jid.ends_with("@g.us"), // Exactly matching Python @property logic
            });
        }

        Ok(chats)
    }

    pub async fn get_chat(
        &self,
        chat_jid: &str,
        include_last_message: bool,
    ) -> Result<Option<Chat>> {
        let mut sql = String::from(
            r#"
            SELECT chats.jid, chats.name, chats.last_message_time,
                   messages.content as last_message, messages.sender as last_sender,
                   messages.is_from_me as last_is_from_me
            FROM chats
            "#,
        );

        if include_last_message {
            sql.push_str(
                r#"
                LEFT JOIN messages ON chats.jid = messages.chat_jid
                AND chats.last_message_time = messages.timestamp
                "#,
            );
        }

        sql.push_str(" WHERE chats.jid = ?");

        let row = sqlx::query(&sql)
            .bind(chat_jid)
            .fetch_optional(&self.pool)
            .await?;

        if let Some(row) = row {
            let jid: String = row.get("jid");
            let last_message_time_str: Option<String> = row.get("last_message_time");
            let last_message_time = last_message_time_str
                .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            Ok(Some(Chat {
                jid: jid.clone(),
                name: row.get("name"),
                last_message_time,
                last_message: row.get("last_message"),
                last_sender: row.get("last_sender"),
                last_is_from_me: row.get("last_is_from_me"),
                is_group: jid.ends_with("@g.us"),
            }))
        } else {
            Ok(None)
        }
    }

    pub async fn get_direct_chat_by_contact(
        &self,
        sender_phone_number: &str,
    ) -> Result<Option<Chat>> {
        let pattern = format!("%{}%", sender_phone_number);
        let row = sqlx::query(
            r#"
            SELECT chats.jid, chats.name, chats.last_message_time,
                   messages.content as last_message, messages.sender as last_sender,
                   messages.is_from_me as last_is_from_me
            FROM chats
            LEFT JOIN messages ON chats.jid = messages.chat_jid
                AND chats.last_message_time = messages.timestamp
            WHERE chats.jid LIKE ? AND chats.jid NOT LIKE '%@g.us'
            LIMIT 1
            "#,
        )
        .bind(pattern)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = row {
            let jid: String = row.get("jid");
            let last_message_time_str: Option<String> = row.get("last_message_time");
            let last_message_time = last_message_time_str
                .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            Ok(Some(Chat {
                jid: jid.clone(),
                name: row.get("name"),
                last_message_time,
                last_message: row.get("last_message"),
                last_sender: row.get("last_sender"),
                last_is_from_me: row.get("last_is_from_me"),
                is_group: jid.ends_with("@g.us"),
            }))
        } else {
            Ok(None)
        }
    }

    pub async fn get_contact_chats(&self, jid: &str, limit: i32, page: i32) -> Result<Vec<Chat>> {
        let offset = page * limit;
        let rows = sqlx::query(
            r#"
            SELECT DISTINCT
                c.jid, c.name, c.last_message_time,
                m.content as last_message, m.sender as last_sender,
                m.is_from_me as last_is_from_me
            FROM chats c
            JOIN messages m ON c.jid = m.chat_jid
            WHERE m.sender = ? OR c.jid = ?
            ORDER BY c.last_message_time DESC
            LIMIT ? OFFSET ?
            "#,
        )
        .bind(jid)
        .bind(jid)
        .bind(limit)
        .bind(offset)
        .fetch_all(&self.pool)
        .await?;

        let mut chats = Vec::new();
        for row in rows {
            let jid: String = row.get("jid");
            let last_message_time_str: Option<String> = row.get("last_message_time");
            let last_message_time = last_message_time_str
                .and_then(|s| DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&Utc));

            chats.push(Chat {
                jid: jid.clone(),
                name: row.get("name"),
                last_message_time,
                last_message: row.get("last_message"),
                last_sender: row.get("last_sender"),
                last_is_from_me: row.get("last_is_from_me"),
                is_group: jid.ends_with("@g.us"),
            });
        }

        Ok(chats)
    }

    pub async fn get_last_interaction(&self, jid: &str) -> Result<Option<Message>> {
        let row = sqlx::query(
            r#"
            SELECT m.timestamp, m.sender, c.name, m.content, m.is_from_me,
                   c.jid, m.id, m.media_type
            FROM messages m
            JOIN chats c ON m.chat_jid = c.jid
            WHERE m.sender = ? OR c.jid = ?
            ORDER BY m.timestamp DESC
            LIMIT 1
            "#,
        )
        .bind(jid)
        .bind(jid)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = row {
            let timestamp_str: String = row.get("timestamp");
            let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|e| WhatsAppMcpError::InvalidInput(format!("Invalid timestamp: {}", e)))?
                .with_timezone(&Utc);

            Ok(Some(Message {
                timestamp,
                sender: row.get("sender"),
                content: row.get("content"),
                is_from_me: row.get("is_from_me"),
                chat_jid: row.get("jid"),
                id: row.get("id"),
                chat_name: row.get("name"),
                media_type: row.get("media_type"),
            }))
        } else {
            Ok(None)
        }
    }

    pub async fn get_message_context(
        &self,
        message_id: &str,
        before: i32,
        after: i32,
    ) -> Result<Option<MessageContext>> {
        // Get target message first - exactly matching Python logic
        let target_row = sqlx::query(
            r#"
            SELECT messages.timestamp, messages.sender, chats.name, messages.content,
                   messages.is_from_me, chats.jid, messages.id, messages.chat_jid,
                   messages.media_type
            FROM messages
            JOIN chats ON messages.chat_jid = chats.jid
            WHERE messages.id = ?
            "#,
        )
        .bind(message_id)
        .fetch_optional(&self.pool)
        .await?;

        let target_row = match target_row {
            Some(row) => row,
            None => return Ok(None), // Python raises ValueError, but None is more idiomatic in Rust
        };

        let chat_jid: String = target_row.get("chat_jid");
        let target_timestamp: String = target_row.get("timestamp");

        let target_timestamp_dt = DateTime::parse_from_rfc3339(&target_timestamp)
            .map_err(|e| WhatsAppMcpError::InvalidInput(format!("Invalid timestamp: {}", e)))?
            .with_timezone(&Utc);

        let target_message = Message {
            timestamp: target_timestamp_dt,
            sender: target_row.get("sender"),
            content: target_row.get("content"),
            is_from_me: target_row.get("is_from_me"),
            chat_jid: target_row.get("jid"),
            id: target_row.get("id"),
            chat_name: target_row.get("name"),
            media_type: target_row.get("media_type"),
        };

        // Get messages before - exactly matching Python query
        let before_rows = sqlx::query(
            r#"
            SELECT messages.timestamp, messages.sender, chats.name, messages.content,
                   messages.is_from_me, chats.jid, messages.id, messages.media_type
            FROM messages
            JOIN chats ON messages.chat_jid = chats.jid
            WHERE messages.chat_jid = ? AND messages.timestamp < ?
            ORDER BY messages.timestamp DESC
            LIMIT ?
            "#,
        )
        .bind(&chat_jid)
        .bind(&target_timestamp)
        .bind(before)
        .fetch_all(&self.pool)
        .await?;

        let mut before_messages = Vec::new();
        for row in before_rows {
            let timestamp_str: String = row.get("timestamp");
            let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|e| WhatsAppMcpError::InvalidInput(format!("Invalid timestamp: {}", e)))?
                .with_timezone(&Utc);

            before_messages.push(Message {
                timestamp,
                sender: row.get("sender"),
                content: row.get("content"),
                is_from_me: row.get("is_from_me"),
                chat_jid: row.get("jid"),
                id: row.get("id"),
                chat_name: row.get("name"),
                media_type: row.get("media_type"),
            });
        }

        // Get messages after - exactly matching Python query
        let after_rows = sqlx::query(
            r#"
            SELECT messages.timestamp, messages.sender, chats.name, messages.content,
                   messages.is_from_me, chats.jid, messages.id, messages.media_type
            FROM messages
            JOIN chats ON messages.chat_jid = chats.jid
            WHERE messages.chat_jid = ? AND messages.timestamp > ?
            ORDER BY messages.timestamp ASC
            LIMIT ?
            "#,
        )
        .bind(&chat_jid)
        .bind(&target_timestamp)
        .bind(after)
        .fetch_all(&self.pool)
        .await?;

        let mut after_messages = Vec::new();
        for row in after_rows {
            let timestamp_str: String = row.get("timestamp");
            let timestamp = DateTime::parse_from_rfc3339(&timestamp_str)
                .map_err(|e| WhatsAppMcpError::InvalidInput(format!("Invalid timestamp: {}", e)))?
                .with_timezone(&Utc);

            after_messages.push(Message {
                timestamp,
                sender: row.get("sender"),
                content: row.get("content"),
                is_from_me: row.get("is_from_me"),
                chat_jid: row.get("jid"),
                id: row.get("id"),
                chat_name: row.get("name"),
                media_type: row.get("media_type"),
            });
        }

        Ok(Some(MessageContext {
            target_message,
            before_messages,
            after_messages,
        }))
    }

    pub async fn get_sender_name(&self, sender_jid: &str) -> Result<String> {
        // First try matching by exact JID - exactly matching Python logic
        let result = sqlx::query("SELECT name FROM chats WHERE jid = ? LIMIT 1")
            .bind(sender_jid)
            .fetch_optional(&self.pool)
            .await?;

        if let Some(row) = result {
            if let Some(name) = row.get::<Option<String>, _>("name") {
                if !name.is_empty() {
                    return Ok(name);
                }
            }
        }

        // If no result, try looking for the number within JIDs
        let phone_part = if sender_jid.contains('@') {
            sender_jid.split('@').next().unwrap_or(sender_jid)
        } else {
            sender_jid
        };

        let pattern = format!("%{}%", phone_part);
        let result = sqlx::query("SELECT name FROM chats WHERE jid LIKE ? LIMIT 1")
            .bind(pattern)
            .fetch_optional(&self.pool)
            .await?;

        if let Some(row) = result {
            if let Some(name) = row.get::<Option<String>, _>("name") {
                if !name.is_empty() {
                    return Ok(name);
                }
            }
        }

        Ok(sender_jid.to_string())
    }
}
