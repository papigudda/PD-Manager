use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{Result, StorageError};
use crate::intervals::ByteIntervalSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersistedStatus {
    Downloading,
    Paused,
    Queued,
    Expired,
    BlockedHtml,
    Error,
    Completed,
}

impl PersistedStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Downloading => "downloading",
            Self::Paused => "paused",
            Self::Queued => "queued",
            Self::Expired => "expired",
            Self::BlockedHtml => "blocked_html",
            Self::Error => "error",
            Self::Completed => "completed",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "downloading" => Self::Downloading,
            "paused" => Self::Paused,
            "queued" => Self::Queued,
            "expired" => Self::Expired,
            "blocked_html" => Self::BlockedHtml,
            "error" => Self::Error,
            "completed" => Self::Completed,
            _ => Self::Paused,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersistedTask {
    pub id: String,
    pub url: String,
    pub origin_page_url: Option<String>,
    pub final_path: String,
    pub part_path: String,
    pub total_bytes: u64,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub status: PersistedStatus,
    pub intervals: ByteIntervalSet,
    pub sha256: Option<String>,
    pub error_message: Option<String>,
    pub updated_at_epoch: u64,
}

/// Validates whether an interrupted download can safely resume against current response metadata.
pub fn validate_resume_metadata(
    saved_total: u64,
    saved_etag: Option<&str>,
    saved_last_mod: Option<&str>,
    new_total: Option<u64>,
    new_etag: Option<&str>,
    new_last_mod: Option<&str>,
) -> Result<()> {
    if let Some(nt) = new_total {
        if saved_total > 0 && nt != saved_total {
            return Err(StorageError::FileChangedOnResume {
                reason: format!("Content-Length changed ({saved_total} -> {nt})"),
            });
        }
    }
    if let (Some(old_e), Some(new_e)) = (saved_etag, new_etag) {
        if old_e != new_e {
            return Err(StorageError::FileChangedOnResume {
                reason: format!("ETag changed ({old_e} -> {new_e})"),
            });
        }
    }
    if let (Some(old_m), Some(new_m)) = (saved_last_mod, new_last_mod) {
        if old_m != new_m {
            return Err(StorageError::FileChangedOnResume {
                reason: format!("Last-Modified changed ({old_m} -> {new_m})"),
            });
        }
    }
    Ok(())
}

pub struct StateStore {
    conn: Connection,
}

impl StateStore {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(db_path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA synchronous=NORMAL;
             CREATE TABLE IF NOT EXISTS tasks (
                 id TEXT PRIMARY KEY,
                 url TEXT NOT NULL,
                 origin_page_url TEXT,
                 final_path TEXT NOT NULL,
                 part_path TEXT NOT NULL,
                 total_bytes INTEGER NOT NULL,
                 etag TEXT,
                 last_modified TEXT,
                 status TEXT NOT NULL,
                 intervals_json TEXT NOT NULL,
                 sha256 TEXT,
                 error_message TEXT,
                 updated_at_epoch INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS recent_folders (
                 folder TEXT PRIMARY KEY,
                 last_used_epoch INTEGER NOT NULL
             );",
        )?;
        Ok(Self { conn })
    }

    pub fn upsert_task(&self, task: &PersistedTask) -> Result<()> {
        let intervals_json = serde_json::to_string(&task.intervals)?;
        self.conn.execute(
            "INSERT INTO tasks (
                id, url, origin_page_url, final_path, part_path, total_bytes,
                etag, last_modified, status, intervals_json, sha256, error_message, updated_at_epoch
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET
                url = excluded.url,
                origin_page_url = excluded.origin_page_url,
                final_path = excluded.final_path,
                part_path = excluded.part_path,
                total_bytes = excluded.total_bytes,
                etag = excluded.etag,
                last_modified = excluded.last_modified,
                status = excluded.status,
                intervals_json = excluded.intervals_json,
                sha256 = excluded.sha256,
                error_message = excluded.error_message,
                updated_at_epoch = excluded.updated_at_epoch",
            params![
                task.id,
                task.url,
                task.origin_page_url,
                task.final_path,
                task.part_path,
                task.total_bytes as i64,
                task.etag,
                task.last_modified,
                task.status.as_str(),
                intervals_json,
                task.sha256,
                task.error_message,
                task.updated_at_epoch as i64,
            ],
        )?;
        Ok(())
    }

    pub fn get_task(&self, id: &str) -> Result<Option<PersistedTask>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, url, origin_page_url, final_path, part_path, total_bytes,
                    etag, last_modified, status, intervals_json, sha256, error_message, updated_at_epoch
             FROM tasks WHERE id = ?1",
        )?;
        let row = stmt
            .query_row(params![id], |r| {
                let intervals_str: String = r.get(9)?;
                let status_str: String = r.get(8)?;
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, i64>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                    status_str,
                    intervals_str,
                    r.get::<_, Option<String>>(10)?,
                    r.get::<_, Option<String>>(11)?,
                    r.get::<_, i64>(12)?,
                ))
            })
            .optional()?;

        let Some((
            id,
            url,
            origin_page_url,
            final_path,
            part_path,
            total_bytes,
            etag,
            last_modified,
            status_str,
            intervals_str,
            sha256,
            error_message,
            updated_at_epoch,
        )) = row
        else {
            return Ok(None);
        };

        let intervals: ByteIntervalSet = serde_json::from_str(&intervals_str)?;
        Ok(Some(PersistedTask {
            id,
            url,
            origin_page_url,
            final_path,
            part_path,
            total_bytes: total_bytes.max(0) as u64,
            etag,
            last_modified,
            status: PersistedStatus::from_str(&status_str),
            intervals,
            sha256,
            error_message,
            updated_at_epoch: updated_at_epoch.max(0) as u64,
        }))
    }

    pub fn list_tasks(&self) -> Result<Vec<PersistedTask>> {
        let mut stmt = self.conn.prepare(
            "SELECT id FROM tasks ORDER BY updated_at_epoch DESC",
        )?;
        let ids: Vec<String> = stmt
            .query_map([], |r| r.get(0))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(t) = self.get_task(&id)? {
                out.push(t);
            }
        }
        Ok(out)
    }

    pub fn delete_task(&self, id: &str) -> Result<()> {
        self.conn.execute("DELETE FROM tasks WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn record_recent_folder(&self, folder: &str) -> Result<()> {
        let now = epoch_now();
        self.conn.execute(
            "INSERT INTO recent_folders (folder, last_used_epoch) VALUES (?1, ?2)
             ON CONFLICT(folder) DO UPDATE SET last_used_epoch = excluded.last_used_epoch",
            params![folder, now as i64],
        )?;
        Ok(())
    }

    pub fn recent_folders(&self, limit: usize) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT folder FROM recent_folders ORDER BY last_used_epoch DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |r| r.get(0))?
            .collect::<std::result::Result<Vec<String>, _>>()?;
        Ok(rows)
    }
}

pub fn epoch_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn sqlite_wal_persists_and_recovers_intervals_across_reopen() {
        let dir = tempdir().unwrap();
        let db_path = dir.path().join("pd-state.sqlite");

        let mut intervals = ByteIntervalSet::new();
        intervals.add_range(0, 1024);
        intervals.add_range(4096, 8192);

        let task = PersistedTask {
            id: "dl-1".into(),
            url: "https://example.org/ubuntu.iso".into(),
            origin_page_url: Some("https://ubuntu.com".into()),
            final_path: "D:\\ISO\\ubuntu.iso".into(),
            part_path: "D:\\ISO\\ubuntu.iso.pdpart".into(),
            total_bytes: 16384,
            etag: Some("\"v1\"".into()),
            last_modified: None,
            status: PersistedStatus::Paused,
            intervals,
            sha256: None,
            error_message: None,
            updated_at_epoch: epoch_now(),
        };

        {
            let store = StateStore::open(&db_path).unwrap();
            store.upsert_task(&task).unwrap();
            store.record_recent_folder("D:\\ISO").unwrap();
        }

        let reopened = StateStore::open(&db_path).unwrap();
        let loaded = reopened.get_task("dl-1").unwrap().unwrap();
        assert_eq!(loaded.intervals.total_downloaded(), 5120);
        assert_eq!(loaded.status, PersistedStatus::Paused);
        assert_eq!(reopened.recent_folders(5).unwrap(), vec!["D:\\ISO"]);
    }

    #[test]
    fn detects_changed_etag_or_size_on_resume() {
        assert!(validate_resume_metadata(1000, Some("\"a\""), None, Some(1000), Some("\"a\""), None).is_ok());
        assert!(validate_resume_metadata(1000, Some("\"a\""), None, Some(1000), Some("\"b\""), None).is_err());
        assert!(validate_resume_metadata(1000, None, None, Some(2000), None, None).is_err());
    }
}
