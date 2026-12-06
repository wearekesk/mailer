//! In-memory registry of CSV import jobs.
//!
//! `services::subscribers::start_import` registers a job here and spawns a
//! tokio task that updates its counters row by row; `importJob(id)` polls a
//! [`JobSnapshot`]. A cancel flag lets "Stop import" interrupt a long run.
//! Skipped rows are buffered (capped) for the skipped-rows CSV download.
//!
//! State is per process and lost on restart. Finished jobs are kept for
//! [`RETENTION_SECS`] so their skipped rows stay downloadable.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Finished jobs are pruned after this long.
pub const RETENTION_SECS: i64 = 24 * 3600;
/// Upper bound on buffered skipped rows per job.
pub const MAX_SKIPPED_ROWS: usize = 50_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    /// Insert new rows, skip existing.
    Add,
    /// Update name/custom fields of existing rows.
    Update,
    /// Mark matching rows unsubscribed.
    Unsubscribe,
    /// Permanently delete matching rows.
    Delete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl ImportStatus {
    pub fn is_finished(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone)]
pub struct SkippedRow {
    pub email: String,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct JobSnapshot {
    pub id: i32,
    pub list_id: i32,
    pub mode: ImportMode,
    pub status: ImportStatus,
    pub filename: Option<String>,
    pub total_rows: Option<i64>,
    pub processed_rows: i64,
    pub affected: i64,
    pub skipped: i64,
    pub error: Option<String>,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

#[derive(Debug)]
struct Inner {
    snap: JobSnapshot,
    skipped_rows: Vec<SkippedRow>,
}

#[derive(Debug)]
pub struct ImportJob {
    cancel: AtomicBool,
    inner: Mutex<Inner>,
}

impl ImportJob {
    pub fn snapshot(&self) -> JobSnapshot {
        self.inner.lock().unwrap().snap.clone()
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }

    pub fn set_running(&self, total_rows: i64) {
        let mut g = self.inner.lock().unwrap();
        g.snap.status = ImportStatus::Running;
        g.snap.total_rows = Some(total_rows);
    }

    /// Count one processed row.
    pub fn row_done(&self, affected: bool) {
        let mut g = self.inner.lock().unwrap();
        g.snap.processed_rows += 1;
        if affected {
            g.snap.affected += 1;
        }
    }

    pub fn skip(&self, email: &str, reason: &str) {
        let mut g = self.inner.lock().unwrap();
        g.snap.processed_rows += 1;
        g.snap.skipped += 1;
        if g.skipped_rows.len() < MAX_SKIPPED_ROWS {
            g.skipped_rows.push(SkippedRow {
                email: email.to_string(),
                reason: reason.to_string(),
            });
        }
    }

    pub fn finish(&self, status: ImportStatus, error: Option<String>) {
        let mut g = self.inner.lock().unwrap();
        g.snap.status = status;
        g.snap.error = error;
        g.snap.finished_at = Some(chrono::Utc::now().timestamp());
    }

    pub fn skipped_rows(&self) -> Vec<SkippedRow> {
        self.inner.lock().unwrap().skipped_rows.clone()
    }
}

fn registry() -> &'static Mutex<HashMap<i32, Arc<ImportJob>>> {
    static REGISTRY: OnceLock<Mutex<HashMap<i32, Arc<ImportJob>>>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Job ids start at the boot time in seconds so ids from a previous process
/// are unlikely to be reused.
fn next_id() -> i32 {
    static NEXT: OnceLock<AtomicI32> = OnceLock::new();
    NEXT.get_or_init(|| AtomicI32::new((chrono::Utc::now().timestamp() & 0x3fff_ffff) as i32))
        .fetch_add(1, Ordering::Relaxed)
}

fn prune(map: &mut HashMap<i32, Arc<ImportJob>>) {
    let cutoff = chrono::Utc::now().timestamp() - RETENTION_SECS;
    map.retain(|_, j| {
        let s = j.inner.lock().unwrap();
        s.snap.finished_at.is_none_or(|f| f > cutoff)
    });
}

/// Register a new queued job for `list_id`.
pub fn begin(list_id: i32, mode: ImportMode, filename: Option<String>) -> Arc<ImportJob> {
    let id = next_id();
    let job = Arc::new(ImportJob {
        cancel: AtomicBool::new(false),
        inner: Mutex::new(Inner {
            snap: JobSnapshot {
                id,
                list_id,
                mode,
                status: ImportStatus::Queued,
                filename,
                total_rows: None,
                processed_rows: 0,
                affected: 0,
                skipped: 0,
                error: None,
                started_at: chrono::Utc::now().timestamp(),
                finished_at: None,
            },
            skipped_rows: Vec::new(),
        }),
    });
    let mut map = registry().lock().unwrap();
    prune(&mut map);
    map.insert(id, job.clone());
    job
}

pub fn get(id: i32) -> Option<Arc<ImportJob>> {
    registry().lock().unwrap().get(&id).cloned()
}

/// The most recent job of a list, if any.
pub fn latest_for_list(list_id: i32) -> Option<Arc<ImportJob>> {
    registry()
        .lock()
        .unwrap()
        .values()
        .filter(|j| j.inner.lock().unwrap().snap.list_id == list_id)
        .max_by_key(|j| {
            let s = j.inner.lock().unwrap();
            (s.snap.started_at, s.snap.id)
        })
        .cloned()
}

/// Whether a job for `list_id` is queued or running.
pub fn running_for_list(list_id: i32) -> bool {
    registry().lock().unwrap().values().any(|j| {
        let s = j.inner.lock().unwrap();
        s.snap.list_id == list_id && !s.snap.status.is_finished()
    })
}

/// Flip the cancel flag; the worker stops before its next row.
pub fn cancel(id: i32) {
    if let Some(j) = get(id) {
        j.cancel.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle() {
        let job = begin(-77, ImportMode::Add, Some("a.csv".into()));
        let id = job.snapshot().id;
        assert!(running_for_list(-77));
        job.set_running(3);
        job.row_done(true);
        job.skip("bad", "Invalid email");
        cancel(id);
        assert!(job.is_cancelled());
        job.finish(ImportStatus::Cancelled, None);
        let s = get(id).unwrap().snapshot();
        assert_eq!((s.processed_rows, s.affected, s.skipped), (2, 1, 1));
        assert_eq!(s.status, ImportStatus::Cancelled);
        assert!(!running_for_list(-77));
        assert_eq!(latest_for_list(-77).unwrap().snapshot().id, id);
        assert_eq!(job.skipped_rows()[0].reason, "Invalid email");
    }
}
