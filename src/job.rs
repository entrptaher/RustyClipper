use crate::engine::{self, MAX_BYTES, PREVIEW_BYTES, TOO_LARGE};
use crate::{
    handoff::{Source, Stamp},
    policy::Recipe,
    settings::Quality,
};
use std::io::BufRead;
use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
};
use tempfile::{NamedTempFile, TempDir, TempPath};

pub const MOVIES: &[&str] = &["mov", "mp4", "m4v", "mkv", "webm"];
pub const AUDIO: &[&str] = &["m4a", "caf", "aac", "wav", "aif", "aiff", "flac", "mp3"];
pub const EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "heic", "heif", "webp", "avif", "tif", "tiff", "bmp", "gif", "mov",
    "mp4", "m4v", "pdf", "m4a", "mp3", "wav", "flac", "aiff", "aif", "aac", "caf", "svg", "webm",
    "mkv",
];

pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

pub enum Input {
    Drop(PathBuf),
    ClipboardFile(PathBuf),
    Image(Vec<u8>),
    Tiff(Vec<u8>),
    Data(&'static str, Vec<u8>),
}

impl Input {
    pub fn name(&self, id: u64) -> String {
        match self {
            Self::Drop(path) | Self::ClipboardFile(path) => path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            Self::Image(_) | Self::Tiff(_) => format!("Clipboard {id}.png"),
            Self::Data(ext, _) => format!("Clipboard {id}.{ext}"),
        }
    }

    pub fn buffered(&self) -> usize {
        if let Self::Image(bytes) | Self::Tiff(bytes) | Self::Data(_, bytes) = self {
            bytes.len()
        } else {
            0
        }
    }
}

pub struct Output {
    pub stamp: Option<Stamp>,
    pub info: String,
    pub before: usize,
    pub after: usize,
    pub path: PathBuf,
    // Clipboard captures live only as long as their row.
    temporary: Option<TempDir>,
}

impl Output {
    pub fn needs_review(&self) -> bool {
        self.info.starts_with("Detail risk") || self.info.contains("Check detail")
    }

    pub fn verify(&self) -> Result<(), String> {
        self.stamp.ok_or(READ_ERROR)?.check(&self.path)
    }

    // A combined budget may require a second encode. Only save the final
    // candidate after the entire group fits, never an intermediate pass.
    pub fn save_verified(&mut self, source: &Source, recipe: &Recipe) -> Result<(), String> {
        if self.temporary.is_none()
            || self.info == "Original kept"
            || (self.info == "Lossless PNG" && self.before == self.after)
        {
            return Ok(());
        }
        source.verify()?;
        self.verify()?;
        let mut name = source.path.with_extension(extension(&self.path));
        if !recipe.folder.as_os_str().is_empty() {
            name = recipe.folder.join(name.file_name().ok_or(SAVE_ERROR)?);
        }
        let file =
            NamedTempFile::new_in(name.parent().ok_or(SAVE_ERROR)?).map_err(|_| SAVE_ERROR)?;
        let copied = std::fs::copy(&self.path, file.path()).map_err(|_| SAVE_ERROR)?;
        if copied != self.after as u64 {
            return Err(SAVE_ERROR.into());
        }
        self.verify()?;
        self.path = publish(&name, file.into_temp_path()).map_err(|_| SAVE_ERROR)?;
        self.stamp = Stamp::read(&self.path);
        self.temporary = None;
        Ok(())
    }

    pub fn read(&self) -> Result<Vec<u8>, &'static str> {
        self.verify().map_err(|_| READ_ERROR)?;
        let bytes = read_limited(File::open(&self.path).map_err(|_| READ_ERROR)?)?;
        if bytes.len() != self.after || self.verify().is_err() {
            return Err("File changed. Drop it again.");
        }
        Ok(bytes)
    }
}

const READ_ERROR: &str = "Can't read file. Check permissions.";
const SAVE_ERROR: &str = "Can't save here. Try a writable folder.";
const WORKER_ERROR: &str = "Compression stopped. Original kept.";

fn read_limited(reader: impl Read) -> Result<Vec<u8>, &'static str> {
    let mut bytes = Vec::new();
    reader
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| READ_ERROR)?;
    if bytes.len() > MAX_BYTES {
        return Err(TOO_LARGE);
    }
    Ok(bytes)
}

pub fn worker(with_preview: bool, tiff: bool, quality: Quality) -> Result<(), &'static str> {
    let input = read_limited(io::stdin().lock())?;
    let converted;
    let png = if tiff {
        converted = rune_transfer::clipboard::tiff_to_png(&input)
            .ok_or("Can't convert this screenshot to PNG.")?;
        converted.png()
    } else {
        input.as_slice()
    };
    let mut preview = Vec::new();
    let result = engine::optimize(png, with_preview.then_some(&mut preview), quality)?;
    let mut out = io::stdout().lock();
    out.write_all(&preview).map_err(|_| WORKER_ERROR)?;
    if tiff {
        // Report savings against the normalized PNG, not the source bitmap.
        out.write_all(&(png.len() as u32).to_le_bytes())
            .map_err(|_| WORKER_ERROR)?;
        out.write_all(result.as_deref().unwrap_or(png))
            .map_err(|_| WORKER_ERROR)?;
    } else if let Some(data) = result {
        out.write_all(&data).map_err(|_| WORKER_ERROR)?;
    }
    Ok(())
}

// The process handle stays available while the background thread blocks on
// its pipes. Never signal by PID, which could refer to a different process.
#[derive(Default)]
struct Slot {
    stopped: bool,
    progress: u8,
    child: Option<Child>,
}

#[derive(Clone, Default)]
pub struct Cancellation(Arc<Mutex<Slot>>);

impl Cancellation {
    pub fn percent(&self) -> u8 {
        self.0.lock().unwrap().progress
    }
    pub fn stop(&self) {
        let mut slot = self.0.lock().unwrap();
        slot.stopped = true;
        if let Some(child) = &mut slot.child {
            let _ = child.kill();
        }
    }

    pub fn stopped(&self) -> bool {
        self.0.lock().unwrap().stopped
    }

    fn attach(&self, mut child: Child) -> Result<(), &'static str> {
        let mut slot = self.0.lock().unwrap();
        if slot.stopped {
            drop(slot);
            let _ = child.kill();
            let _ = child.wait();
            return Err(WORKER_ERROR);
        }
        slot.child = Some(child);
        Ok(())
    }
}

fn compress(
    input: &[u8],
    tiff: bool,
    cancel: &Cancellation,
    quality: Quality,
) -> Result<Vec<u8>, String> {
    let mut child = Command::new(std::env::current_exe().map_err(|_| WORKER_ERROR)?)
        .arg(if tiff {
            "--tiff-worker"
        } else {
            "--queue-worker"
        })
        .arg(quality.argument())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| WORKER_ERROR)?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    cancel.attach(child)?;
    let sent = stdin.write_all(input);
    drop(stdin);
    // Drain both pipes concurrently. Keep any diagnostic bounded.
    let mut bytes = Vec::new();
    let mut error = Vec::new();
    let limit = MAX_BYTES + PREVIEW_BYTES + if tiff { 4 } else { 0 };
    let received = std::thread::scope(|scope| {
        scope.spawn(|| {
            let _ = stderr.take(4096).read_to_end(&mut error);
        });
        stdout.take((limit + 1) as u64).read_to_end(&mut bytes)
    });
    let mut child = cancel.0.lock().unwrap().child.take().unwrap();
    let status = child.wait().map_err(|_| WORKER_ERROR)?;
    if status.code() == Some(2) {
        return Err(String::from_utf8_lossy(&error).trim().to_string());
    }
    if sent.is_err()
        || received.is_err()
        || !status.success()
        || bytes.len() < PREVIEW_BYTES
        || bytes.len() > limit
        || cancel.stopped()
    {
        return Err(WORKER_ERROR.into());
    }
    Ok(bytes)
}

fn publish(path: &Path, mut staging: TempPath) -> io::Result<PathBuf> {
    let ext = extension(path);
    for n in 1..=1000 {
        let mut name = path.file_stem().unwrap_or_default().to_owned();
        name.push(if n == 1 {
            format!(".small.{ext}")
        } else {
            format!(".small-{n}.{ext}")
        });
        let dest = path.with_file_name(name);
        match staging.persist_noclobber(&dest) {
            Ok(_) => return Ok(dest),
            Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => staging = e.path,
            Err(e) => return Err(e.error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

// The UI commits a prepared result only if its exact queue entry still exists.
// Cancelling in the gap between compression and delivery drops all staging.
pub struct Prepared {
    pub thumbnail: Vec<u8>,
    output: Output,
    staging: Option<TempPath>,
    _scratch: Option<TempDir>,
}

impl Prepared {
    pub fn commit(mut self) -> Result<(Output, Vec<u8>), String> {
        if let Some(file) = self.staging {
            self.output.path = publish(&self.output.path, file).map_err(|_| SAVE_ERROR)?;
        }
        self.output.stamp = Stamp::read(&self.output.path);
        self.output.verify()?;
        if self.output.path.metadata().map_err(|_| READ_ERROR)?.len() != self.output.after as u64 {
            return Err(READ_ERROR.into());
        }
        Ok((self.output, self.thumbnail))
    }
}

fn stage(
    source: Option<PathBuf>,
    name: &str,
    before: usize,
    data: &[u8],
    thumbnail: Vec<u8>,
) -> Result<Prepared, String> {
    let mut staging = None;
    let (path, temporary) = if let Some(source) = source {
        if before > data.len() {
            let folder = source.parent().unwrap_or_else(|| Path::new("."));
            let mut file = NamedTempFile::new_in(folder).map_err(|_| SAVE_ERROR)?;
            file.write_all(data).map_err(|_| SAVE_ERROR)?;
            file.as_file().sync_all().map_err(|_| SAVE_ERROR)?;
            staging = Some(file.into_temp_path());
        }
        (source, None)
    } else {
        let dir = tempfile::tempdir().map_err(|_| SAVE_ERROR)?;
        let path = dir.path().join(name);
        std::fs::write(&path, data).map_err(|_| SAVE_ERROR)?;
        (path, Some(dir))
    };
    let output = Output {
        stamp: None,
        info: String::new(),
        before,
        after: data.len(),
        path,
        temporary,
    };
    Ok(Prepared {
        output,
        staging,
        _scratch: None,
        thumbnail,
    })
}

pub fn run(src: &Source, cancel: &Cancellation, recipe: &Recipe) -> Result<Prepared, String> {
    src.verify()?;
    let path = &src.path;
    let ext = extension(path);
    if !EXTENSIONS.contains(&ext.as_str()) {
        return Err("Unsupported file type".into());
    }
    let save = src.from_drop && !recipe.temporary && recipe.batch_limits.total == 0;
    let dest = if save && !recipe.folder.as_os_str().is_empty() {
        recipe.folder.join(path.file_name().ok_or(SAVE_ERROR)?)
    } else {
        path.clone()
    };
    if cancel.stopped() {
        return Err(WORKER_ERROR.into());
    }
    let lossless = recipe.quality == Quality::Lossless;
    if lossless && recipe.requires_output(&ext) {
        return Err("Lossless cannot apply edits. Choose Smart or clear edits.".into());
    }
    if lossless && ext != "png" {
        // Even a TIFF clipboard conversion can discard color depth. Use the
        // verified source directly for formats without a lossless optimizer.
        let bytes = path.metadata().map_err(|_| READ_ERROR)?.len() as usize;
        if bytes == 0 {
            return Err("Empty file".into());
        }
        if recipe.target > 0 && bytes > recipe.target {
            return Err(format!(
                "Lossless needs {}. Try Smart.",
                recipe.batch_limits.display(bytes)
            ));
        }
        return Ok(Prepared {
            output: Output {
                stamp: src.stamp,
                before: bytes,
                after: bytes,
                info: "Original kept".into(),
                path: path.clone(),
                temporary: None,
            },
            staging: None,
            _scratch: None,
            thumbnail: vec![0; PREVIEW_BYTES],
        });
    }
    if (ext == "png" || src.tiff) && !recipe.requires_output(&ext) {
        let input = read_limited(File::open(path).map_err(|_| READ_ERROR)?)?;
        let result = compress(&input, src.tiff, cancel, recipe.quality)?;
        let (thumbnail, smaller) = result.split_at(PREVIEW_BYTES);
        let (before, data) = if src.tiff {
            let (length, png) = smaller.split_first_chunk::<4>().ok_or(WORKER_ERROR)?;
            (u32::from_le_bytes(*length) as usize, png)
        } else {
            (
                input.len(),
                if smaller.is_empty() {
                    &input[..]
                } else {
                    smaller
                },
            )
        };
        let data = if !src.tiff && !recipe.use_candidate(&ext, before, data.len()) {
            &input[..]
        } else {
            data
        };
        if data.len() > before || !data.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(WORKER_ERROR.into());
        }
        if recipe.target == 0 || data.len() <= recipe.target {
            let original = if data.len() == before {
                path.clone()
            } else {
                dest
            };
            let name = path.with_extension("png");
            let mut prepared = stage(
                save.then_some(original),
                &name.file_name().unwrap().to_string_lossy(),
                before,
                data,
                thumbnail.to_vec(),
            )?;
            prepared.output.info = "Lossless PNG".into();
            return Ok(prepared);
        }
        if lossless {
            return Err(format!(
                "Lossless needs {}. Try Smart.",
                recipe.batch_limits.display(data.len())
            ));
        }
        if !recipe.allow_resize {
            return Err("PNG exceeds limit. Allow resize or choose WebP.".into());
        }
    }
    native(path.clone(), dest, save, recipe, cancel)
}

pub fn media_worker() -> io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    if let Some(macos) = exe.parent().filter(|p| p.ends_with("Contents/MacOS")) {
        return Ok(macos.join("../Helpers/MediaWorker"));
    }
    Ok(PathBuf::from(env!("OUT_DIR")).join("MediaWorker"))
}

// Large inputs never travel through the PNG pipes. The native worker has
// only staging paths for output. The UI owns the final, no-clobber rename.
fn native(
    path: PathBuf,
    dest_path: PathBuf,
    save: bool,
    recipe: &Recipe,
    cancel: &Cancellation,
) -> Result<Prepared, String> {
    if cancel.stopped() {
        return Err(WORKER_ERROR.into());
    }
    let before = path.metadata().map_err(|_| READ_ERROR)?.len() as usize;
    let work = if save {
        tempfile::tempdir_in(dest_path.parent().unwrap_or(Path::new(".")))
    } else {
        tempfile::tempdir()
    }
    .map_err(|_| SAVE_ERROR)?;
    std::fs::write(
        work.path().join("recipe.json"),
        serde_json::to_vec(recipe).map_err(|_| SAVE_ERROR)?,
    )
    .map_err(|_| SAVE_ERROR)?;
    let mut child = Command::new(media_worker().map_err(|_| WORKER_ERROR)?)
        .arg(&path)
        .arg(work.path())
        .arg(recipe.quality.argument())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Media worker unavailable. Rebuild RustyClipper.")?;
    let stdout = child.stdout.take().unwrap();
    cancel.attach(child)?;
    let mut response = String::new();
    for line in io::BufReader::new(stdout.take(64 * 1024))
        .lines()
        .map_while(Result::ok)
    {
        if let Some(p) = line.strip_prefix('@').and_then(|v| v.parse::<u8>().ok()) {
            cancel.0.lock().unwrap().progress = p.min(99);
        } else {
            response = line;
        }
    }
    let mut child = cancel.0.lock().unwrap().child.take().unwrap();
    let status = child.wait().map_err(|_| WORKER_ERROR)?;
    let ext = response.trim();
    if status.code() == Some(2) && !ext.is_empty() {
        return Err(ext.into());
    }
    if cancel.stopped()
        || !status.success()
        || !matches!(
            ext,
            "jpg" | "heic" | "png" | "mp4" | "pdf" | "avif" | "webp" | "gif" | "m4a"
        )
    {
        return Err(WORKER_ERROR.into());
    }
    let candidate = work.path().join(format!("result.{ext}"));
    let len = candidate.metadata().map_err(|_| WORKER_ERROR)?.len() as usize;
    if len == 0 {
        return Err(WORKER_ERROR.into());
    }
    let thumbnail = std::fs::read(work.path().join("preview.rgba"))
        .ok()
        .filter(|v| v.len() == PREVIEW_BYTES)
        .unwrap_or_else(|| vec![0; PREVIEW_BYTES]);
    if recipe.target != 0
        && len > recipe.target
        && (before > recipe.target || recipe.requires_output(&extension(&path)))
    {
        return Err("Over budget. Raise the limit or allow resize.".into());
    }
    let use_candidate = recipe.use_candidate(&extension(&path), before, len)
        && (recipe.target == 0 || len <= recipe.target);
    let mut output = Output {
        stamp: None,
        info: if use_candidate {
            std::fs::read_to_string(work.path().join("details")).unwrap_or_default()
        } else {
            "Original kept".into()
        },
        before,
        after: before,
        path,
        temporary: None,
    };
    let mut staging = None;
    let mut scratch = None;
    if use_candidate {
        output.path = dest_path;
        output.after = len;
        output.path.set_extension(ext);
        if save {
            staging = Some(TempPath::try_from_path(candidate).map_err(|_| SAVE_ERROR)?);
            scratch = Some(work);
        } else {
            let dest = work.path().join(output.path.file_name().ok_or(SAVE_ERROR)?);
            std::fs::rename(candidate, &dest).map_err(|_| SAVE_ERROR)?;
            output.path = dest;
            output.temporary = Some(work);
        }
    }
    Ok(Prepared {
        output,
        staging,
        thumbnail,
        _scratch: scratch,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_the_drop_hands_off_only_files_ready_at_mouse_down() {
        use crate::{State, panel};
        use rune::{Env, Runtime};
        let add = |s: &mut State| {
            s.queue.add(vec![Input::Image(vec![])], None).unwrap();
            let (id, _, _) = s.queue.start_next().unwrap();
            let bytes = crate::engine::tests::sample();
            let result = stage(
                None,
                &format!("Capture {id}.png"),
                bytes.len(),
                &bytes,
                vec![0; PREVIEW_BYTES],
            );
            s.queue.finish(id, result);
        };
        let mut state = State::default();
        add(&mut state);
        add(&mut state);
        for item in &mut state.queue.items {
            item.selected = true;
        }
        let mut rt = Runtime::new(state, panel::view, panel::DROP_SIZE, Env::new(true, 2.));
        rt.set_os_drag(true);
        rt.frame(0.);
        let (x, y) = rt.find("drop").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.01);
        add(&mut rt.state);
        rt.pointer_move(x + 17., y);
        rt.frame(0.03);
        let drag = rt.take_drag_out().expect("native drag-out");
        assert!(drag.item.is_files_only());
        assert!(drag.item.drag_image().is_some());
        assert!(drag.item.plain_text().is_none());
        assert!(!drag.item.allows_move());
        let paths = drag.item.paths();
        assert_eq!(paths.len(), 2);
        assert!(paths[0].ends_with("Capture 1.png") && paths[1].ends_with("Capture 2.png"));
        assert!(paths.iter().all(|p| p.is_file()));
        assert!(!rt.state.expanded);
    }

    #[test]
    fn never_overwrites_input_or_existing_results() {
        let workspace = tempfile::tempdir().unwrap();
        let src = workspace.path().join("バナー.test.png");
        std::fs::write(&src, b"original").unwrap();
        let save = |bytes: &[u8]| {
            stage(Some(src.clone()), "", 8, bytes, vec![])
                .unwrap()
                .commit()
                .unwrap()
                .0
                .path
        };
        let first = save(b"first");
        let second = save(b"second");
        assert_eq!(second.file_name().unwrap(), "バナー.test.small-2.png");
        assert_eq!(std::fs::read(src).unwrap(), b"original");
        assert_eq!(std::fs::read(first).unwrap(), b"first");
        assert_eq!(std::fs::read(second).unwrap(), b"second");
        assert_eq!(workspace.path().read_dir().unwrap().count(), 3);
    }

    #[test]
    fn abandoned_result_never_publishes() {
        let workspace = tempfile::tempdir().unwrap();
        let src = workspace.path().join("source.png");
        let prepared = stage(Some(src), "", 12, b"smaller", vec![]).unwrap();
        drop(prepared);
        assert_eq!(workspace.path().read_dir().unwrap().count(), 0);
    }

    #[test]
    fn cancellation_terminates_running_child_and_covers_spawn_race() {
        let waiting = || {
            Command::new("/bin/cat")
                .stdin(Stdio::piped())
                .spawn()
                .unwrap()
        };
        let token = Cancellation::default();
        token.attach(waiting()).unwrap();
        token.stop();
        let mut child = token.0.lock().unwrap().child.take().unwrap();
        assert!(!child.wait().unwrap().success());
        assert!(token.attach(waiting()).is_err());
    }
}
