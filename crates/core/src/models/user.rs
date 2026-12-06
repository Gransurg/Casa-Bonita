use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct User {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub created_at: i64,
}

impl User {
    pub fn new(id: i64, username: String, password_hash: String, created_at: i64) -> Self {
        Self {
            id,
            username,
            password_hash,
            created_at,
        }
    }
}
