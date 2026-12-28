//! Notices changes other programs make to the open files.

use crate::access::is_inside;
use crate::tree;
pub use notify::RecommendedWatcher;
use notify::{RecursiveMode, Watcher};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

/// Reports changed files below the folder `path`, or of the single file `path`, in batches: a batch ends
/// when 250 ms pass without a change. Stops when the returned watcher is dropped.
pub fn watch(path: &Path, on_change: impl Fn(Vec<PathBuf>) + Send + 'static) -> Option<RecommendedWatcher> {
    let (tx, rx) = mpsc::channel::<PathBuf>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        for p in res.into_iter().flat_map(|event| event.paths) {
            let _ = tx.send(p);
        }
    })
    .ok()?;
    let root = path.to_path_buf();
    let single = !path.is_dir();
    if single {
        // The folder, not the file: a program that saves by replacing the file would end a watch on the file.
        watcher.watch(path.parent()?, RecursiveMode::NonRecursive).ok()?;
    } else {
        watcher.watch(path, RecursiveMode::Recursive).ok()?;
    }
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut batch = vec![first];
            while let Ok(p) = rx.recv_timeout(Duration::from_millis(250)) {
                batch.push(p);
            }
            batch.retain(|p| {
                if single {
                    return is_inside(&root, p);
                }
                let first = p.strip_prefix(&root).ok().and_then(|r| r.components().next());
                !first.is_some_and(|c| tree::is_ignored(&c.as_os_str().to_string_lossy()))
            });
            batch.sort();
            batch.dedup();
            if !batch.is_empty() {
                on_change(batch);
            }
        }
    });
    Some(watcher)
}
