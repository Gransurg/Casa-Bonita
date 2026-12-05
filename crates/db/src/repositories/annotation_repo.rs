use rusqlite::{params, Connection, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationRecord {
    pub id: i64,
    pub book_id: i64,
    pub annotation_type: String,
    pub text_content: Option<String>,
    pub note_content: Option<String>,
    pub created_at: String,
    pub chapter_index: usize,
    pub page_index: usize,
}

pub struct AnnotationRepository;

impl AnnotationRepository {
    pub fn get_notes_by_book(conn: &Connection, book_id: i64) -> Result<Vec<AnnotationRecord>> {
        let mut stmt = conn.prepare(
            r#"
            SELECT
                id,
                book_id,
                type,
                text_content,
                note_content,
                created_at,
                chapter_index,
                page_index
            FROM annotations
            WHERE book_id = ?1
              AND type IN ('note', 'highlight')
            ORDER BY id DESC
            "#,
        )?;

        let rows = stmt.query_map(params![book_id], |row| {
            let chapter_idx: i64 = row.get(6)?;
            let page_idx: i64 = row.get(7)?;

            Ok(AnnotationRecord {
                id: row.get(0)?,
                book_id: row.get(1)?,
                annotation_type: row.get(2)?,
                text_content: row.get(3)?,
                note_content: row.get(4)?,
                created_at: row.get(5)?,
                chapter_index: chapter_idx.max(0) as usize,
                page_index: page_idx.max(0) as usize,
            })
        })?;

        let mut items = Vec::new();
        for item in rows {
            items.push(item?);
        }

        Ok(items)
    }

    pub fn insert_note(
        conn: &Connection,
        book_id: i64,
        chapter_index: usize,
        page_index: usize,
        text_content: Option<&str>,
        note_content: Option<&str>,
    ) -> Result<i64> {
        let ann_type = if note_content
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
        {
            "note"
        } else {
            "highlight"
        };

        let clean_text = text_content
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let clean_note = note_content
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        conn.execute(
            r#"
            INSERT INTO annotations (
                book_id,
                type,
                text_content,
                note_content,
                chapter_index,
                page_index
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            "#,
            params![
                book_id,
                ann_type,
                clean_text,
                clean_note,
                chapter_index as i64,
                page_index as i64,
            ],
        )?;

        Ok(conn.last_insert_rowid())
    }

    pub fn delete_by_id(conn: &Connection, annotation_id: i64) -> Result<()> {
        conn.execute(
            "DELETE FROM annotations WHERE id = ?1",
            params![annotation_id],
        )?;
        Ok(())
    }
}
