use crate::settings::Quality;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Recipe {
    pub quality: Quality,
    pub batch_limits: Limits,
    pub image: String,
    pub max_edge: u32,
    pub start: f64,
    pub end: f64,
    pub mute: bool,
    pub strip: bool,
    pub ocr: bool,
    pub compatible: bool,
    pub temporary: bool,
    pub folder: PathBuf,
    pub target: usize,
    pub allow_resize: bool,
    pub smart: bool,
}

impl Recipe {
    pub fn prepare_video_target(&mut self, path: &std::path::Path) {
        if self.quality == Quality::Smart
            && self.batch_limits.total != 0
            && crate::job::MOVIES.contains(&crate::job::extension(path).as_str())
        {
            self.target = strictest(self.target, self.batch_limits.combined());
        }
    }

    pub fn requires_output(&self, ext: &str) -> bool {
        self.strip
            || self.compatible
            || match ext {
                "pdf" => self.ocr,
                "mov" | "mp4" | "m4v" | "mkv" | "webm" => {
                    self.start > 0. || self.end > 0. || self.mute || self.max_edge > 0
                }
                "wav" | "flac" | "mp3" | "aiff" | "aac" | "m4a" | "aif" | "caf" => {
                    self.start > 0. || self.end > 0.
                }
                _ => !self.image.is_empty() || self.max_edge > 0,
            }
    }
    pub fn use_candidate(&self, ext: &str, before: usize, after: usize) -> bool {
        self.requires_output(ext)
            || after <= before * 97 / 100
            || (self.target > 0 && before > self.target && after <= self.target)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Limits {
    pub per_file: usize,
    pub total: usize,
    pub headroom: u8,
    pub max_files: usize,
    pub allowed: String,
    pub binary: bool,
}

pub fn strictest(a: usize, b: usize) -> usize {
    if a == 0 || b == 0 { a.max(b) } else { a.min(b) }
}

impl Limits {
    fn effective(&self, bytes: usize) -> usize {
        if bytes == 0 {
            0
        } else {
            (bytes.saturating_mul(100 - self.headroom.min(99) as usize) / 100).max(1)
        }
    }
    pub fn each(&self) -> usize {
        self.effective(self.per_file)
    }
    pub fn combined(&self) -> usize {
        self.effective(self.total)
    }
    pub fn accepts(&self, ext: &str) -> bool {
        self.allowed.trim().is_empty()
            || self.allowed.split([',', ' ', ';']).any(|part| {
                let part = part.trim_start_matches('.');
                part.eq_ignore_ascii_case(ext)
                    || (matches!(ext, "jpeg" | "jpg")
                        && matches!(part.to_ascii_lowercase().as_str(), "jpeg" | "jpg"))
            })
    }
    pub fn display(&self, bytes: usize) -> String {
        if self.binary {
            format!("{:.2} MiB", bytes as f64 / 1048576.)
        } else if bytes < 1_000_000 {
            format!("{:.1} KB", bytes as f64 / 1000.)
        } else {
            format!("{:.2} MB", bytes as f64 / 1e6)
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub limits: Limits,
    pub recipe: Recipe,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Custom".into(),
            limits: Limits::default(),
            recipe: Recipe {
                smart: true,
                allow_resize: true,
                ..Default::default()
            },
        }
    }
}

// Level the largest files first. A small screenshot or a locked document never
// surrenders bytes just because a different item is heavy.
pub fn allocate(
    entries: &[(usize, bool, usize)],
    total: usize,
) -> Result<Vec<usize>, &'static str> {
    let mut available = if total == 0 { usize::MAX } else { total };
    let mut caps = Vec::with_capacity(entries.len());
    for &(size, locked, limit) in entries {
        if locked {
            if limit > 0 && size > limit {
                return Err("A locked file exceeds its limit");
            }
            available = available
                .checked_sub(size)
                .ok_or("Locked files exceed the budget")?;
            caps.push(size);
        } else {
            caps.push(strictest(size, limit));
        }
    }
    let mut adjustable: Vec<_> = entries
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.1)
        .map(|(i, _)| i)
        .collect();
    if available < adjustable.len() {
        return Err("No room left. Unlock a file or raise the limit");
    }
    adjustable.sort_by_key(|&i| caps[i]);
    for (j, &i) in adjustable.iter().enumerate() {
        caps[i] = caps[i].min(available / (adjustable.len() - j));
        available -= caps[i];
    }
    Ok(caps)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn review_example_and_locks() {
        let files = [(593964, true, 0), (1099182, false, 0), (495767, true, 0)];
        assert_eq!(allocate(&files, 2000000).unwrap(), [593964, 910269, 495767]);
        assert_eq!(allocate(&files, 0).unwrap(), [593964, 1099182, 495767]);
        assert!(allocate(&files, 900000).is_err());
    }
    #[test]
    fn per_file_combined_and_headroom() {
        let l = Limits {
            total: 2000,
            per_file: 1000,
            headroom: 10,
            ..Default::default()
        };
        assert_eq!(
            allocate(
                &[
                    (100, false, l.each()),
                    (2000, false, l.each()),
                    (2000, false, l.each())
                ],
                l.combined()
            )
            .unwrap(),
            [100, 850, 850]
        );
        assert!(allocate(&[(1000, true, l.each())], 0).is_err());
    }
    #[test]
    fn crossing_a_limit_beats_skip_threshold() {
        let r = Recipe {
            target: 2_000_000,
            ..Default::default()
        };
        assert!(r.use_candidate("jpg", 2_010_000, 1_990_000));
        assert!(!Recipe::default().use_candidate("jpg", 2_010_000, 1_990_000));
    }
}
