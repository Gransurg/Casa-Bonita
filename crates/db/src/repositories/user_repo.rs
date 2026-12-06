use rusqlite::{params, Connection, Result};

#[derive(Debug, Clone)]
pub struct UserRecord {
    pub id: i64,
    pub username: String,
    pub password_hash: String,
    pub created_at: String,
}

pub struct UserRepository;

impl UserRepository {
    pub fn insert_user(conn: &Connection, username: &str, password_hash: &str) -> Result<i64> {
        conn.execute(
            r#"
            INSERT INTO Users (username, password_hash)
            VALUES (?1, ?2)
            "#,
            params![username, password_hash],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn find_by_username(conn: &Connection, username: &str) -> Result<Option<UserRecord>> {
        let mut stmt = conn.prepare(
            r#"
            SELECT id, username, password_hash, created_at
            FROM Users
            WHERE username = ?1
            "#,
        )?;

        let mut rows = stmt.query_map(params![username], |row| {
            Ok(UserRecord {
                id: row.get(0)?,
                username: row.get(1)?,
                password_hash: row.get(2)?,
                created_at: row.get(3)?,
            })
        })?;

        if let Some(row) = rows.next() {
            Ok(Some(row?))
        } else {
            Ok(None)
        }
    }
}
