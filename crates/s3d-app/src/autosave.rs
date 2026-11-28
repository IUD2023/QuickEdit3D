//! Periodic autosave to the app's data folder and crash recovery on next start.
//!
//! Windows: %APPDATA%\QuickEdit3D\data\recovery\  (via eframe::storage_dir)
//!
//! Each running instance writes its own `autosave-<session>.3mf` and keeps
//! `autosave-<session>.lock` locked while it runs, so a second instance neither overwrites
//! nor offers (or deletes) the first one's work. An autosave whose lock is free is from a
//! session that didn't close cleanly.

use crate::app::RecoveryInfo;
use s3d_core::io::{self, IoObject};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Bumped by every clear: a write that started before it must not bring the file back.
static CLEARS: AtomicU64 = AtomicU64::new(0);
/// Held while files are renamed into place or removed.
static FILES: Mutex<()> = Mutex::new(());
/// A crashed session's files whose work is now loaded here (removed once ours are written).
static ADOPTED: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);

struct Session {
    id: String,
    _lock: Option<File>,
}

fn dir() -> Option<PathBuf> {
    eframe::storage_dir("QuickEdit3D").map(|d| d.join("recovery"))
}

/// This instance: its id, and its lock taken (once, at the first use).
fn session() -> &'static Session {
    static S: OnceLock<Session> = OnceLock::new();
    S.get_or_init(|| {
        let millis = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
        let id = format!("{}-{millis}", std::process::id());
        let lock = dir().and_then(|d| {
            std::fs::create_dir_all(&d).ok()?;
            let f = File::create(lock_path(&d, &id)).ok()?;
            f.try_lock().ok()?;
            Some(f)
        });
        Session { id, _lock: lock }
    })
}

fn model_path(d: &Path, id: &str) -> PathBuf {
    d.join(format!("autosave-{id}.3mf"))
}

fn lock_path(d: &Path, id: &str) -> PathBuf {
    d.join(format!("autosave-{id}.lock"))
}

/// The note of which file the autosave belongs to, next to the model.
fn meta_of(model: &Path) -> PathBuf {
    model.with_extension("txt")
}

/// Write the scene in a background thread (atomically via a temp file).
pub fn write_async(objs: Vec<IoObject>, original: Option<PathBuf>, busy: Arc<AtomicBool>) {
    let Some(d) = dir() else { return };
    let id = session().id.clone();
    let gen = CLEARS.load(Ordering::SeqCst);
    busy.store(true, Ordering::Relaxed);
    std::thread::spawn(move || {
        let res = (|| -> s3d_core::Result<()> {
            std::fs::create_dir_all(&d)?;
            let tmp = d.join(format!("autosave-{id}.tmp.3mf"));
            io::save(&tmp, &objs)?;
            if !commit(&tmp, &model_path(&d, &id), original.as_deref(), gen)? {
                return Ok(());
            }
            // the crashed session's work is in our autosave now
            for p in ADOPTED.lock().unwrap().drain(..) {
                remove_files(&p);
            }
            Ok(())
        })();
        if let Err(e) = res {
            log::warn!("autosave failed: {e}");
        }
        busy.store(false, Ordering::Relaxed);
    });
}

/// Move a written autosave into place, unless the recovery files were cleared since the
/// write started (`gen`): then it's thrown away. Returns whether it was kept.
fn commit(tmp: &Path, model: &Path, original: Option<&Path>, gen: u64) -> std::io::Result<bool> {
    let _g = FILES.lock().unwrap_or_else(|e| e.into_inner());
    if CLEARS.load(Ordering::SeqCst) != gen {
        let _ = std::fs::remove_file(tmp);
        return Ok(false);
    }
    std::fs::rename(tmp, model)?;
    std::fs::write(meta_of(model), original.map(|p| p.display().to_string()).unwrap_or_default())?;
    Ok(true)
}

fn remove_files(model: &Path) {
    let _ = std::fs::remove_file(model);
    let _ = std::fs::remove_file(meta_of(model));
}

/// Remove this session's recovery files (after a clean save / exit). Wins over an
/// autosave still being written.
pub fn clear() {
    let _g = FILES.lock().unwrap_or_else(|e| e.into_inner());
    CLEARS.fetch_add(1, Ordering::SeqCst);
    if let Some(d) = dir() {
        remove_files(&model_path(&d, &session().id));
    }
    for p in ADOPTED.lock().unwrap().drain(..) {
        remove_files(&p);
    }
}

/// Clean exit: nothing to recover, and this session's lock goes too.
pub fn shutdown() {
    clear();
    if let Some(d) = dir() {
        let _ = std::fs::remove_file(lock_path(&d, &session().id));
    }
}

/// The recovered work was loaded here: its files go once this session has saved it.
pub fn adopt(model: &Path) {
    if is_recovery_file(model) {
        ADOPTED.lock().unwrap().push(model.to_path_buf());
    }
}

/// Throw away a crashed session's autosave (Discard).
pub fn discard(model: &Path) {
    let _g = FILES.lock().unwrap_or_else(|e| e.into_inner());
    remove_files(model);
    let _ = std::fs::remove_file(model.with_extension("lock"));
}

/// A leftover autosave from a session that didn't close cleanly (the newest one).
pub fn find_recovery() -> Option<RecoveryInfo> {
    find_in(&dir()?, &session().id)
}

/// Whether the session `id` that wrote files in `d` is still running (holds its lock).
fn running(d: &Path, id: &str) -> bool {
    match std::fs::OpenOptions::new().read(true).write(true).open(lock_path(d, id)) {
        Ok(f) => matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)),
        Err(_) => false,
    }
}

fn find_in(d: &Path, own: &str) -> Option<RecoveryInfo> {
    let mut best: Option<(std::time::SystemTime, PathBuf)> = None;
    for e in std::fs::read_dir(d).ok()?.flatten() {
        let path = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        // autosave.3mf: from versions before per-session files
        let id = match name.strip_prefix("autosave-").and_then(|n| n.strip_suffix(".3mf")) {
            Some(id) if id.ends_with(".tmp") => continue,
            Some(id) => Some(id.to_string()),
            None if name == "autosave.3mf" => None,
            None => {
                // a lock left by a session that ended without autosaving
                if let Some(id) = name.strip_prefix("autosave-").and_then(|n| n.strip_suffix(".lock")) {
                    if id != own && !running(d, id) && !model_path(d, id).exists() {
                        let _ = std::fs::remove_file(&path);
                    }
                }
                continue;
            }
        };
        if id.as_deref().is_some_and(|id| id == own || running(d, id)) {
            continue;
        }
        let Some(modified) = e.metadata().ok().and_then(|m| m.modified().ok()) else { continue };
        if best.as_ref().is_none_or(|b| modified > b.0) {
            best = Some((modified, path));
        }
    }
    let (modified, file) = best?;
    let age_minutes = modified.elapsed().map(|d| d.as_secs() / 60).unwrap_or(0);
    let original = std::fs::read_to_string(meta_of(&file))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    Some(RecoveryInfo { file, original, age_minutes })
}

pub fn is_recovery_file(p: &Path) -> bool {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    dir().is_some_and(|d| p.parent() == Some(d.as_path())) && name.starts_with("autosave") && name.ends_with(".3mf")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("s3d_autosave_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn skips_running_sessions_and_own() {
        let d = temp("find");
        std::fs::write(model_path(&d, "own"), "x").unwrap();
        // another instance that is still running
        std::fs::write(model_path(&d, "live"), "x").unwrap();
        let lock = File::create(lock_path(&d, "live")).unwrap();
        lock.try_lock().unwrap();
        assert!(find_in(&d, "own").is_none());
        // a crashed one (lock free) with the file it belonged to
        std::fs::write(model_path(&d, "dead"), "x").unwrap();
        std::fs::write(meta_of(&model_path(&d, "dead")), "C:/x/part.3mf\n").unwrap();
        File::create(lock_path(&d, "dead")).unwrap();
        let r = find_in(&d, "own").unwrap();
        assert_eq!(r.file, model_path(&d, "dead"));
        assert_eq!(r.original, Some(PathBuf::from("C:/x/part.3mf")));
        // its lock is no longer held: found; a stale lock without a model is tidied away
        File::create(lock_path(&d, "gone")).unwrap();
        find_in(&d, "own");
        assert!(!lock_path(&d, "gone").exists());
        assert!(lock_path(&d, "live").exists());
        drop(lock);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn clear_wins_over_a_write_in_flight() {
        let d = temp("commit");
        let (tmp, model) = (d.join("t.tmp.3mf"), d.join("autosave-x.3mf"));
        std::fs::write(&tmp, "new").unwrap();
        let gen = CLEARS.load(Ordering::SeqCst);
        CLEARS.fetch_add(1, Ordering::SeqCst); // a clear happened meanwhile
        assert!(!commit(&tmp, &model, None, gen).unwrap());
        assert!(!model.exists() && !tmp.exists());
        std::fs::write(&tmp, "new").unwrap();
        let gen = CLEARS.load(Ordering::SeqCst);
        assert!(commit(&tmp, &model, Some(Path::new("a.3mf")), gen).unwrap());
        assert_eq!(std::fs::read_to_string(meta_of(&model)).unwrap(), "a.3mf");
        let _ = std::fs::remove_dir_all(&d);
    }
}
