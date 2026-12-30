use std::path::Path;

use game_core::{Category, Difficulty, QuestionId};
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::Question;

const SCHEMA_VERSION: i32 = 1;

const SCHEMA: &str = "
CREATE TABLE question (
    id TEXT PRIMARY KEY,
    category TEXT NOT NULL,
    difficulty TEXT NOT NULL,
    status TEXT NOT NULL,
    body TEXT NOT NULL
);
CREATE INDEX question_pool ON question (category, difficulty, status);
-- No foreign keys: what the players did with a question outlives a content update.
CREATE TABLE used (seq INTEGER PRIMARY KEY AUTOINCREMENT, question_id TEXT NOT NULL UNIQUE);
CREATE TABLE discarded (question_id TEXT PRIMARY KEY);
CREATE TABLE reported (question_id TEXT PRIMARY KEY);
CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL);
";

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("stored data: {0}")]
    Json(#[from] serde_json::Error),
}

type Result<T> = std::result::Result<T, StoreError>;

/// Which questions may come up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pool {
    ReviewedOnly,
    /// For development, while the content has not been reviewed by a person.
    IncludingDrafts,
}

pub struct Store {
    db: Connection,
    pool: Pool,
}

impl Store {
    pub fn open(path: &Path, pool: Pool, content: &[Question]) -> Result<Self> {
        Self::prepare(Connection::open(path)?, pool, content)
    }

    pub fn in_memory(pool: Pool, content: &[Question]) -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?, pool, content)
    }

    fn prepare(mut db: Connection, pool: Pool, content: &[Question]) -> Result<Self> {
        let version: i32 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let tx = db.transaction()?;
        if version < SCHEMA_VERSION {
            tx.execute_batch(SCHEMA)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        tx.execute("DELETE FROM question", [])?;
        {
            let mut insert = tx.prepare("INSERT INTO question VALUES (?1, ?2, ?3, ?4, ?5)")?;
            for q in content {
                insert.execute(params![
                    q.id.0,
                    q.category.id(),
                    q.difficulty.id(),
                    q.status.id(),
                    serde_json::to_string(q)?
                ])?;
            }
        }
        tx.commit()?;
        Ok(Store { db, pool })
    }

    pub fn question(&self, id: &QuestionId) -> Result<Option<Question>> {
        let body: Option<String> = self
            .db
            .query_row("SELECT body FROM question WHERE id = ?1", [&id.0], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(body.map(|b| serde_json::from_str(&b)).transpose()?)
    }

    /// Picks an unused question of the difficulty asked for, then of the nearest ones, and only then
    /// repeats, starting with the one seen longest ago. `roll` decides among equals.
    pub fn pick(
        &self,
        category: Category,
        difficulty: Difficulty,
        current: Option<&QuestionId>,
        roll: u32,
    ) -> Result<Option<QuestionId>> {
        for level in difficulty.nearest() {
            let fresh = self.available(category, level, "u.seq IS NULL", "q.id")?;
            if !fresh.is_empty() {
                return Ok(Some(fresh[roll as usize % fresh.len()].clone()));
            }
        }
        let mut only_current = None;
        for level in difficulty.nearest() {
            for id in self.available(category, level, "u.seq IS NOT NULL", "u.seq")? {
                if Some(&id) != current {
                    return Ok(Some(id));
                }
                only_current = Some(id);
            }
        }
        Ok(only_current)
    }

    fn available(
        &self,
        category: Category,
        difficulty: Difficulty,
        condition: &str,
        order: &str,
    ) -> Result<Vec<QuestionId>> {
        let statuses = match self.pool {
            Pool::ReviewedOnly => "'reviewed'",
            Pool::IncludingDrafts => "'reviewed', 'draft'",
        };
        let sql = format!(
            "SELECT q.id FROM question q LEFT JOIN used u ON u.question_id = q.id
             WHERE q.category = ?1 AND q.difficulty = ?2 AND q.status IN ({statuses}) AND {condition}
               AND q.id NOT IN (SELECT question_id FROM discarded)
               AND q.id NOT IN (SELECT question_id FROM reported)
             ORDER BY {order}"
        );
        let mut statement = self.db.prepare_cached(&sql)?;
        let ids = statement.query_map([category.id(), difficulty.id()], id_column)?;
        Ok(ids.collect::<rusqlite::Result<_>>()?)
    }

    pub fn mark_used(&self, id: &QuestionId) -> Result<()> {
        // REPLACE gives it a new sequence number, so it goes to the back of the queue.
        self.db.execute(
            "INSERT OR REPLACE INTO used (question_id) VALUES (?1)",
            [&id.0],
        )?;
        Ok(())
    }

    pub fn discard(&self, id: &QuestionId) -> Result<()> {
        self.db
            .execute("INSERT OR IGNORE INTO discarded VALUES (?1)", [&id.0])?;
        Ok(())
    }

    pub fn report(&self, id: &QuestionId) -> Result<()> {
        self.db
            .execute("INSERT OR IGNORE INTO reported VALUES (?1)", [&id.0])?;
        Ok(())
    }

    /// Oldest first.
    pub fn used(&self) -> Result<Vec<QuestionId>> {
        self.ids("SELECT question_id FROM used ORDER BY seq")
    }

    pub fn discarded(&self) -> Result<Vec<QuestionId>> {
        self.ids("SELECT question_id FROM discarded ORDER BY question_id")
    }

    pub fn reported(&self) -> Result<Vec<QuestionId>> {
        self.ids("SELECT question_id FROM reported ORDER BY question_id")
    }

    fn ids(&self, sql: &str) -> Result<Vec<QuestionId>> {
        let mut statement = self.db.prepare_cached(sql)?;
        let ids = statement.query_map([], id_column)?;
        Ok(ids.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.db.execute(
            "INSERT OR REPLACE INTO setting VALUES (?1, ?2)",
            params_from_iter([key, &serde_json::to_string(value)?]),
        )?;
        Ok(())
    }

    pub fn load<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let value: Option<String> = self
            .db
            .query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?;
        Ok(value.map(|v| serde_json::from_str(&v)).transpose()?)
    }

    pub fn forget(&self, key: &str) -> Result<()> {
        self.db
            .execute("DELETE FROM setting WHERE key = ?1", [key])?;
        Ok(())
    }
}

fn id_column(row: &Row) -> rusqlite::Result<QuestionId> {
    row.get(0).map(QuestionId)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Status;

    fn question(id: &str, difficulty: Difficulty) -> Question {
        Question {
            id: id.into(),
            category: Category::Science,
            difficulty,
            text: format!("¿{id}?"),
            answer: "Tres".into(),
            accepted: vec![],
            wrong_options: vec!["Uno".into(), "Dos".into()],
            note: "Nota.".into(),
            source_url: None,
            status: Status::Draft,
        }
    }

    fn store() -> Store {
        use Difficulty::*;
        let content = [
            question("e1", Easy),
            question("m1", Medium),
            question("m2", Medium),
            question("h1", Hard),
        ];
        Store::in_memory(Pool::IncludingDrafts, &content).unwrap()
    }

    fn draw(store: &Store, difficulty: Difficulty, current: Option<&QuestionId>) -> String {
        let id = store
            .pick(Category::Science, difficulty, current, 0)
            .unwrap()
            .unwrap();
        store.mark_used(&id).unwrap();
        id.0
    }

    #[test]
    fn nothing_repeats_until_the_category_runs_out_and_then_the_oldest_comes_first() {
        let store = store();
        let drawn: Vec<String> = (0..4)
            .map(|_| draw(&store, Difficulty::Medium, None))
            .collect();
        assert_eq!(drawn, ["m1", "m2", "e1", "h1"]);
        assert_eq!(draw(&store, Difficulty::Medium, None), "m1");
        assert_eq!(draw(&store, Difficulty::Medium, None), "m2");
        assert_eq!(draw(&store, Difficulty::Medium, None), "m1");
    }

    #[test]
    fn the_open_question_is_not_replaced_by_itself() {
        let store = store();
        for id in ["e1", "h1", "m1", "m2"] {
            store.mark_used(&id.into()).unwrap();
        }
        assert_eq!(draw(&store, Difficulty::Medium, Some(&"m1".into())), "m2");
    }

    #[test]
    fn discarded_and_reported_questions_never_come_back() {
        let store = store();
        store.discard(&"m1".into()).unwrap();
        store.report(&"m2".into()).unwrap();
        let drawn: Vec<String> = (0..4)
            .map(|_| draw(&store, Difficulty::Medium, None))
            .collect();
        assert_eq!(
            drawn,
            ["e1", "h1", "e1", "e1"],
            "easy is as near to medium as hard, and comes first"
        );
    }

    #[test]
    fn drafts_stay_out_of_the_reviewed_pool() {
        let store =
            Store::in_memory(Pool::ReviewedOnly, &[question("e1", Difficulty::Easy)]).unwrap();
        assert_eq!(
            store
                .pick(Category::Science, Difficulty::Easy, None, 0)
                .unwrap(),
            None
        );
    }

    #[test]
    fn an_empty_category_has_nothing_to_pick() {
        assert_eq!(
            store()
                .pick(Category::Arts, Difficulty::Easy, None, 0)
                .unwrap(),
            None
        );
    }

    #[test]
    fn what_was_used_survives_reopening_with_new_content() {
        let path = std::env::temp_dir().join(format!("questions-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let old = [question("e1", Difficulty::Easy)];
        let store = Store::open(&path, Pool::IncludingDrafts, &old).unwrap();
        draw(&store, Difficulty::Easy, None);
        store.save("game", &vec![1, 2]).unwrap();
        drop(store);

        let new = [
            question("e1", Difficulty::Easy),
            question("e2", Difficulty::Easy),
        ];
        let store = Store::open(&path, Pool::IncludingDrafts, &new).unwrap();
        assert_eq!(draw(&store, Difficulty::Easy, None), "e2");
        assert_eq!(store.load::<Vec<i32>>("game").unwrap(), Some(vec![1, 2]));
        store.forget("game").unwrap();
        assert_eq!(store.load::<Vec<i32>>("game").unwrap(), None);
        std::fs::remove_file(&path).unwrap();
    }
}
