use anyhow::{Context, Result};
use rusqlite::Connection;
use sha2::{Digest, Sha256};

use crate::config::Config;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS action_cache (
    id INTEGER PRIMARY KEY,
    test_hash TEXT NOT NULL,
    url_pattern TEXT NOT NULL,
    a11y_fingerprint TEXT NOT NULL,
    action_type TEXT NOT NULL,
    action_data TEXT NOT NULL,
    confidence REAL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    last_used_at TEXT NOT NULL DEFAULT (datetime('now')),
    hit_count INTEGER DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_cache_lookup
    ON action_cache(test_hash, url_pattern);
"#;

fn open_db(cfg: &Config) -> Result<Connection> {
    let conn = Connection::open(&cfg.cache_db)
        .with_context(|| format!("Failed to open cache DB at {:?}", cfg.cache_db))?;
    conn.execute_batch(SCHEMA)?;
    Ok(conn)
}

pub fn hash_step(step_text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(step_text.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Look up a cached action for a step + URL combination.
pub fn lookup(cfg: &Config, step_text: &str, url: &str) -> Result<Option<String>> {
    let conn = open_db(cfg)?;
    let step_hash = hash_step(step_text);

    let mut stmt = conn.prepare(
        "SELECT action_data FROM action_cache
         WHERE test_hash = ?1 AND url_pattern = ?2
         ORDER BY hit_count DESC, last_used_at DESC
         LIMIT 1",
    )?;

    let result = stmt
        .query_row(rusqlite::params![step_hash, url], |row| {
            row.get::<_, String>(0)
        })
        .ok();

    if result.is_some() {
        // Update hit count and last_used_at
        conn.execute(
            "UPDATE action_cache SET hit_count = hit_count + 1, last_used_at = datetime('now')
             WHERE test_hash = ?1 AND url_pattern = ?2",
            rusqlite::params![step_hash, url],
        )?;
        tracing::debug!("Cache HIT for step: {step_text}");
    }

    Ok(result)
}

/// Store an action in the cache.
pub fn store(
    cfg: &Config,
    step_text: &str,
    url: &str,
    a11y_fingerprint: &str,
    action_type: &str,
    action_data: &str,
    confidence: Option<f64>,
) -> Result<()> {
    let conn = open_db(cfg)?;
    let step_hash = hash_step(step_text);

    conn.execute(
        "INSERT INTO action_cache (test_hash, url_pattern, a11y_fingerprint, action_type, action_data, confidence)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![step_hash, url, a11y_fingerprint, action_type, action_data, confidence],
    )?;

    tracing::debug!("Cached action for step: {step_text}");
    Ok(())
}

/// Print cache statistics.
pub fn print_stats(cfg: &Config) -> Result<()> {
    let conn = open_db(cfg)?;

    let total: i64 = conn.query_row("SELECT COUNT(*) FROM action_cache", [], |r| r.get(0))?;
    let total_hits: i64 = conn.query_row(
        "SELECT COALESCE(SUM(hit_count), 0) FROM action_cache",
        [],
        |r| r.get(0),
    )?;

    println!("testx cache stats:");
    println!("  Cached actions: {total}");
    println!("  Total cache hits: {total_hits}");

    if total > 0 {
        let avg_hits: f64 = conn.query_row(
            "SELECT AVG(hit_count) FROM action_cache",
            [],
            |r| r.get(0),
        )?;
        println!("  Avg hits per entry: {avg_hits:.1}");
    }

    Ok(())
}

/// Clear cache entries.
pub fn clear(cfg: &Config, test_filter: Option<&str>) -> Result<()> {
    let conn = open_db(cfg)?;

    let deleted = if let Some(filter) = test_filter {
        let hash = hash_step(filter);
        conn.execute(
            "DELETE FROM action_cache WHERE test_hash = ?1",
            [hash],
        )?
    } else {
        conn.execute("DELETE FROM action_cache", [])?
    };

    println!("Cleared {deleted} cache entries.");
    Ok(())
}
