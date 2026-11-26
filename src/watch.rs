use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use walkdir::WalkDir;

const WATCHED_EXTENSIONS: &[&str] = &[
    "cpp", "cc", "c", "cu", "cuh", "cxx", "h", "hpp", "hxx", "h++", "td", "cmake",
];

const WATCHED_FILES: &[&str] = &["catch.toml", "extra.cmake", "CMakeLists.txt"];

/// Snapshot mapping project-relative file paths to their modification timestamps.
pub type WatchSnapshot = BTreeMap<PathBuf, SystemTime>;

pub fn collect_watch_snapshot(root_dir: &Path) -> WatchSnapshot {
    let mut snapshot = WatchSnapshot::new();

    for file_name in WATCHED_FILES {
        let p = root_dir.join(file_name);
        if p.is_file() {
            if let Ok(meta) = p.metadata() {
                if let Ok(mtime) = meta.modified() {
                    snapshot.insert(PathBuf::from(file_name), mtime);
                }
            }
        }
    }

    for entry in WalkDir::new(root_dir)
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !matches!(name.as_ref(), "build" | ".git" | ".catch" | "target" | ".vscode")
        })
        .filter_map(|e| e.ok())
    {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let is_watched_ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|ext| WATCHED_EXTENSIONS.contains(&ext))
            .unwrap_or(false);
        let is_watched_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .map(|name| WATCHED_FILES.contains(&name))
            .unwrap_or(false);

        if is_watched_ext || is_watched_name {
            if let Ok(rel) = path.strip_prefix(root_dir) {
                if let Ok(meta) = entry.metadata() {
                    if let Ok(mtime) = meta.modified() {
                        snapshot.insert(rel.to_path_buf(), mtime);
                    }
                }
            }
        }
    }

    snapshot
}

/// Return a list of changed, added, or removed relative paths between two snapshots.
pub fn diff_snapshots(prev: &WatchSnapshot, next: &WatchSnapshot) -> Vec<PathBuf> {
    let mut changed = Vec::new();

    for (path, mtime) in next {
        match prev.get(path) {
            Some(old_mtime) if old_mtime == mtime => {}
            _ => changed.push(path.clone()),
        }
    }

    for path in prev.keys() {
        if !next.contains_key(path) {
            changed.push(path.clone());
        }
    }

    changed.sort();
    changed
}

/// Poll for source or configuration changes and invoke `on_change` whenever files change.
pub fn watch_project<F>(root_dir: &Path, interval_ms: u64, mut on_change: F) -> Result<()>
where
    F: FnMut(&[PathBuf]) -> Result<()>,
{
    let interval = Duration::from_millis(interval_ms.max(100));
    let mut snapshot = collect_watch_snapshot(root_dir);

    println!(
        "Watching {} for changes (poll interval: {}ms). Press Ctrl+C to stop.",
        root_dir.display(),
        interval.as_millis()
    );

    on_change(&[])?;

    loop {
        std::thread::sleep(interval);
        let next = collect_watch_snapshot(root_dir);
        let changed = diff_snapshots(&snapshot, &next);
        if !changed.is_empty() {
            println!("\nChange detected:");
            for p in changed.iter().take(5) {
                println!("  - {}", p.display());
            }
            if changed.len() > 5 {
                println!("  ... and {} more file(s)", changed.len() - 5);
            }
            snapshot = next;
            if let Err(e) = on_change(&changed) {
                eprintln!("Error: {:#}", e);
            }
            println!("\nWatching for changes...");
        }
    }
}
