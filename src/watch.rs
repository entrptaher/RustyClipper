//! A watched folder feeds the tray without changing the outgoing selection.
//! Only an acknowledged enqueue retires a revision. A full tray postpones it.
use crate::{Input, State, clipboard, handoff::Stamp, job, policy::Recipe, queue::Queue};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

type Inventory = BTreeMap<PathBuf, Stamp>;
const POLL: Duration = Duration::from_secs(2);

fn candidate(path: &Path) -> bool {
    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
        return false;
    };
    if stem.starts_with('.') || !job::EXTENSIONS.contains(&job::extension(path).as_str()) {
        return false;
    }
    // Suppress our actual output suffixes but keep names like chart.small.detail.png.
    !stem.ends_with(".small")
        && !stem
            .rsplit_once(".small-")
            .is_some_and(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

fn scan(root: &Path) -> io::Result<Inventory> {
    let mut files = Inventory::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if !candidate(&path) || !entry.file_type()?.is_file() {
            continue;
        }
        if let Some(stamp) = Stamp::read(&path) {
            files.insert(path, stamp);
        }
    }
    Ok(files)
}

#[derive(Default)]
struct Watch {
    previous: Inventory,
    accepted: Inventory,
    initialized: bool,
}

impl Watch {
    fn observe(&mut self, files: Inventory) -> Inventory {
        // Existing files are never imported when the user turns watching on.
        if !self.initialized {
            self.accepted = files.clone();
            self.initialized = true;
        }
        self.accepted.retain(|p, _| files.contains_key(p));
        let stable = files
            .iter()
            .filter(|(path, stamp)| {
                self.previous.get(*path) == Some(*stamp) && self.accepted.get(*path) != Some(*stamp)
            })
            .take(clipboard::LIMIT)
            .map(|(p, s)| (p.clone(), *s))
            .collect();
        self.previous = files;
        stable
    }
}

#[derive(Default)]
struct Receipt {
    accepted: Inventory,
    added: usize,
    full: bool,
}

fn admit(queue: &mut Queue, files: Inventory, recipe: Recipe) -> Receipt {
    let mut receipt = Receipt::default();
    let mut batch = Vec::new();
    for (path, stamp) in files {
        if queue
            .items
            .iter()
            .any(|r| r.source.path == path && r.source.stamp == Some(stamp))
        {
            receipt.accepted.insert(path, stamp);
            continue;
        }
        if queue.items.len() + batch.len() >= clipboard::LIMIT {
            receipt.full = true;
            break;
        }
        // Recheck after the UI handoff: replacing a still-copying file or swapping
        // it for a symlink must not bypass the two-observation stability period.
        let Ok(metadata) = path.symlink_metadata() else {
            continue;
        };
        if !metadata.is_file() || stamp.check(&path).is_err() {
            continue;
        }
        if metadata.len() == 0 {
            // Ignore a persistent placeholder, allowing files later in sort
            // order to progress. Writing any data creates a fresh revision.
            receipt.accepted.insert(path, stamp);
            continue;
        }
        batch.push((path, stamp));
    }
    if !batch.is_empty() {
        let inputs = batch.iter().map(|(p, _)| Input::Drop(p.clone())).collect();
        let begin = queue.items.len();
        if queue
            .enqueue(inputs, None, recipe, true, false, true)
            .is_ok()
        {
            // A file may be replaced between the check above and capture.
            // Delay that path until its new revision is stable.
            for (i, (path, stamp)) in batch.into_iter().enumerate().rev() {
                if queue.items[begin + i].source.stamp == Some(stamp) {
                    receipt.added += 1;
                    receipt.accepted.insert(path, stamp);
                } else {
                    queue.items.remove(begin + i);
                }
            }
        }
    }
    receipt
}

impl State {
    pub fn watch_folder(&mut self) {
        if let Some(old) = self.watch_token.take() {
            old.store(true, Ordering::Release);
        }
        let root = self.settings.watch.clone();
        let Some(app) = self.app.clone() else { return };
        if self.headless || !root.is_absolute() {
            return;
        }
        let stopped = Arc::new(AtomicBool::new(false));
        self.watch_token = Some(stopped.clone());
        std::thread::spawn(move || {
            let mut watch = Watch::default();
            let mut full = false;
            let mut offline = false;
            while !stopped.load(Ordering::Acquire) {
                let files = match scan(&root) {
                    Ok(files) => {
                        offline = false;
                        watch.observe(files)
                    }
                    Err(_) => {
                        // Don't erase the accepted set during permission failures
                        // or when an external drive is temporarily disconnected.
                        watch.previous.clear();
                        if !offline {
                            let token = stopped.clone();
                            app.update(move |s, tx| {
                                if !token.load(Ordering::Acquire) {
                                    s.notify("Watched folder unavailable. Retrying…", tx);
                                }
                            });
                            offline = true;
                        }
                        Inventory::new()
                    }
                };
                if !files.is_empty() {
                    let token = stopped.clone();
                    let (send, recv) = mpsc::channel();
                    app.update(move |s, tx| {
                        if token.load(Ordering::Acquire) {
                            return;
                        }
                        let receipt = admit(&mut s.queue, files, s.settings.recipe());
                        if receipt.full && !full {
                            s.notify("Tray full. Folder imports will retry.", tx);
                        }
                        if receipt.added > 0 {
                            if s.expanded {
                                s.expand(true, tx);
                            }
                            s.pump();
                        }
                        let _ = send.send(receipt);
                    });
                    // Never post a second batch until the main thread has
                    // acknowledged this one, even during a native modal dialog.
                    loop {
                        if stopped.load(Ordering::Acquire) {
                            return;
                        }
                        match recv.recv_timeout(POLL) {
                            Ok(receipt) => {
                                full = receipt.full;
                                watch.accepted.extend(receipt.accepted);
                                break;
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => continue,
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        }
                    }
                } else {
                    full = false;
                }
                std::thread::sleep(POLL);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_existing_files_outputs_and_links_and_debounces_rewrites() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let existing = root.join("existing.png");
        fs::write(&existing, b"a").unwrap();
        let mut watch = Watch::default();
        assert!(watch.observe(scan(root).unwrap()).is_empty());
        for name in [
            ".hidden.png",
            "skip.small.png",
            "skip.small-23.jpg",
            "notes.txt",
        ] {
            fs::write(root.join(name), b"test").unwrap();
        }
        std::os::unix::fs::symlink(&existing, root.join("link.png")).unwrap();
        fs::create_dir(root.join("not-a-file.mp4")).unwrap();
        let file = root.join("new.small.detail.PNG");
        fs::write(&file, b"still").unwrap();
        assert!(watch.observe(scan(root).unwrap()).is_empty());
        fs::write(&file, b"complete").unwrap();
        assert!(watch.observe(scan(root).unwrap()).is_empty());
        let ready = watch.observe(scan(root).unwrap());
        assert_eq!(ready.len(), 1);
        assert!(ready.contains_key(&file));
        fs::write(&file, b"changed since polling").unwrap();
        assert_eq!(
            admit(&mut Queue::default(), ready, Recipe::default()).added,
            0
        );
    }

    #[test]
    fn backpressure_keeps_each_revision_until_accepted_and_never_selects_watched_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut queue = Queue::default();
        let mut watch = Watch::default();
        watch.observe(scan(root).unwrap());
        for name in ["one.png", "two.pdf", "three.mp4"] {
            fs::write(root.join(name), b"sample").unwrap();
        }
        let initial = (0..clipboard::LIMIT - 1)
            .map(|_| Input::Drop(root.join("manual.jpg")))
            .collect();
        queue.add(initial, None).unwrap();
        assert!(watch.observe(scan(root).unwrap()).is_empty());
        for expected in [1, 0, 1, 1, 0] {
            let pending = watch.observe(scan(root).unwrap());
            let receipt = admit(&mut queue, pending, Recipe::default());
            assert_eq!(receipt.added, expected);
            watch.accepted.extend(receipt.accepted);
            if expected == 0 || watch.accepted.len() == 2 {
                queue.remove(queue.items[0].id);
            }
        }
        assert_eq!(watch.accepted.len(), 3);
        assert_eq!(queue.items.iter().filter(|r| r.is_watch).count(), 3);
        assert!(queue.items.iter().all(|r| r.selected != r.is_watch));
    }
}
