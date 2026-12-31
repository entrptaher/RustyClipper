//! `rustyclipper compress` — the tray's engine with no window attached.

use crate::{
    handoff::Source,
    job::{self, Cancellation, Input, Output},
    policy::{self, Recipe},
    settings::Quality,
};
use serde::Serialize;
use std::cmp::Ordering;
use std::path::PathBuf;

const USAGE: &str = "\
rustyclipper compress [OPTIONS] <FILE>...

Compress files with optional size limits with the same engine the menu bar app uses.

  --max-size <SIZE>   Cap every file. 2000000, 2MB, 500KB or 2MiB
  --total <SIZE>      Cap the whole run. Nothing is written unless all of it fits.
  --quality <LEVEL>   smart (default), lossless or aggressive
                      Legacy high, balanced and small remain available
  --format <EXT>      Convert stills to jpg, png, heic, avif, webp or gif
  --max-edge <PX>     Longest side of a still image or video frame
  --strip             Drop location and camera metadata, then verify it is gone
  --no-resize         Never shrink dimensions to reach a cap
  --out <DIR>         Write results here instead of beside each original
  --json              Print one JSON object on stdout
  -q, --quiet         Print nothing but errors
  -h, --help          Show this help

Exit status: 0 every file compressed, 1 something failed or missed a cap,
2 the arguments were wrong.
";

pub fn main(args: &[String]) -> i32 {
    let options = match parse(args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            print!("{USAGE}");
            return 0;
        }
        Err(error) => {
            eprintln!("rustyclipper: {error}\n\n{USAGE}");
            return 2;
        }
    };
    let outcome = match run(&options) {
        Ok(outcome) => outcome,
        Err(error) => {
            eprintln!("rustyclipper: {error}");
            return 1;
        }
    };
    print(&outcome, &options);
    if let Some(error) = &outcome.failure {
        eprintln!("rustyclipper: {error}");
        eprintln!(
            "rustyclipper: {}",
            if outcome.report.written {
                "some files were written before this failed."
            } else {
                "nothing was written."
            }
        );
    }
    i32::from(!outcome.report.ok)
}

/// The same compression as `main`, with nothing printed. Used by the MCP server.
pub fn execute(args: &[String]) -> Result<Outcome, String> {
    let options = parse(args)?.ok_or("No files given")?;
    run(&options)
}

pub struct Outcome {
    pub report: Report,
    /// Why a combined budget could not be met, if it could not.
    pub failure: Option<String>,
}

fn run(options: &Options) -> Result<Outcome, String> {
    if !options.recipe.folder.as_os_str().is_empty() {
        std::fs::create_dir_all(&options.recipe.folder).map_err(|error| {
            format!("can't create {}: {error}", options.recipe.folder.display())
        })?;
    }

    let mut rows = Vec::with_capacity(options.files.len());
    for (id, input) in options.files.iter().enumerate() {
        let mut row = Row {
            before: input.metadata().map_or(0, |m| m.len() as usize),
            input: input.clone(),
            source: None,
            recipe: options.recipe.clone(),
            output: None,
            error: None,
            published: false,
        };
        if !input.is_file() {
            row.error = Some("No such file".into());
        } else if !job::EXTENSIONS.contains(&job::extension(input).as_str()) {
            row.error = Some(format!("Unsupported file type .{}", job::extension(input)));
        } else {
            match Source::capture(Input::Drop(input.clone()), id as u64 + 1) {
                Ok(source) => {
                    row.recipe.prepare_video_target(&source.path);
                    row.source = Some(source);
                    // Uncapped writes must publish in argument order, even with duplicate names.
                    if options.recipe.batch_limits.total == 0 {
                        attempt(&mut row);
                    }
                }
                Err(error) => row.error = Some(error.into()),
            }
        }
        rows.push(row);
    }

    // A combined budget is settled as a group, so a file that cannot be made to
    // fit leaves the rest unpublished. Files already written stay written.
    let mut failure = None;
    if options.recipe.batch_limits.total != 0 {
        failure = settle(&mut rows).err();
    } else {
        for row in &mut rows {
            row.published = row.output.is_some();
        }
    }
    Ok(Outcome {
        report: report(&rows, failure.is_none()),
        failure,
    })
}

struct Row {
    input: PathBuf,
    before: usize,
    source: Option<Source>,
    recipe: Recipe,
    output: Option<Output>,
    error: Option<String>,
    /// True once this row's output reached its final place on disk.
    published: bool,
}

impl Row {
    fn failure(&self) -> String {
        format!(
            "{}: {}",
            self.input.display(),
            self.error.as_deref().unwrap_or("not compressed")
        )
    }
}

fn attempt(row: &mut Row) {
    let Some(source) = row.source.as_ref() else {
        return;
    };
    // The child-process slot belongs to this attempt, never to a sibling.
    let cancel = Cancellation::default();
    match job::run(source, &cancel, &row.recipe).and_then(|p| p.commit().map(|(o, _)| o)) {
        Ok(output) => {
            row.output = Some(output);
            row.error = None;
        }
        Err(error) => {
            row.output = None;
            row.error = Some(error);
        }
    }
}

// A total budget keeps every attempt in private staging. Only settle() can
// publish, after all workers join and the original ordered checks pass.
fn staged_attempts(rows: &mut [Row]) {
    let pending = rows
        .iter_mut()
        .filter(|r| r.source.is_some() && r.output.is_none());
    #[cfg(feature = "parallel-batch")]
    if std::thread::available_parallelism().is_ok_and(|n| n.get() > 1) {
        let (small, main): (Vec<_>, Vec<_>) = pending.partition(|row| {
            row.before <= 12 * 1024 * 1024
                && matches!(
                    job::extension(&row.input).as_str(),
                    "png" | "jpg" | "jpeg" | "webp"
                )
        });
        // One ordinary lane and at most one extra lane for small stills.
        // Never overlap two video, document or large image workers.
        let overlap = !small.is_empty() && small.len() + main.len() > 1;
        let small = std::sync::Mutex::new(small.into_iter());
        let drain = || loop {
            let next = small.lock().unwrap().next();
            let Some(row) = next else { break };
            attempt(row);
        };
        std::thread::scope(|scope| {
            if overlap {
                // The caller drains any remaining jobs, including on spawn failure.
                let _ = std::thread::Builder::new().spawn_scoped(scope, drain);
            }
            main.into_iter().for_each(attempt);
            drain();
        });
        return;
    }
    pending.for_each(attempt);
}

// Mirrors Queue::settle: level the group, re-encode whatever is over its share,
// then publish only once the whole group fits.
fn settle(rows: &mut [Row]) -> Result<(), String> {
    staged_attempts(rows);
    let limits = rows[0].recipe.batch_limits.clone();
    for _ in 0..3 {
        let sizes: Vec<_> = rows
            .iter()
            .map(|row| {
                let output = row.output.as_ref().ok_or_else(|| row.failure())?;
                Ok((
                    output.after,
                    false,
                    policy::strictest(limits.each(), row.recipe.target),
                ))
            })
            .collect::<Result<_, String>>()?;
        let caps = policy::allocate(&sizes, limits.combined()).map_err(String::from)?;
        let mut jobs = 0;
        for (row, cap) in rows.iter_mut().zip(caps) {
            if row.output.as_ref().is_some_and(|o| o.after > cap) {
                row.recipe.target = cap;
                row.output = None;
                jobs += 1;
            }
        }
        if jobs == 0 {
            break;
        }
        staged_attempts(rows);
    }
    check(rows)?;
    for Row {
        source,
        output,
        recipe,
        published,
        ..
    } in rows.iter_mut()
    {
        let (Some(source), Some(output)) = (source.as_ref(), output.as_mut()) else {
            return Err("A file failed before the batch could be saved".into());
        };
        // save_verified returns without moving anything when there is nothing
        // to publish, so the path only changes on a real write.
        let staged = output.path.clone();
        output.save_verified(source, recipe)?;
        *published = output.path != staged;
    }
    Ok(())
}

fn check(rows: &[Row]) -> Result<(), String> {
    let limits = &rows[0].recipe.batch_limits;
    let mut total = 0;
    for row in rows {
        let Some(output) = row.output.as_ref() else {
            return Err(row.failure());
        };
        let cap = policy::strictest(limits.each(), row.recipe.target);
        if cap > 0 && output.after > cap {
            return Err(format!(
                "{} is {} over its limit",
                row.input.display(),
                limits.display(output.after - cap)
            ));
        }
        total += output.after;
    }
    if limits.combined() > 0 && total > limits.combined() {
        return Err(format!(
            "{} over total",
            limits.display(total - limits.combined())
        ));
    }
    Ok(())
}

#[derive(Serialize)]
pub struct Report {
    pub ok: bool,
    pub written: bool,
    pub before: usize,
    pub after: usize,
    pub files: Vec<FileReport>,
}

#[derive(Serialize)]
pub struct FileReport {
    pub input: String,
    pub output: Option<String>,
    pub published: bool,
    pub before: usize,
    pub after: usize,
    pub info: String,
    pub error: Option<String>,
}

fn report(rows: &[Row], settled: bool) -> Report {
    let mut report = Report {
        ok: settled && rows.iter().all(|row| row.error.is_none()),
        written: false,
        before: 0,
        after: 0,
        files: Vec::with_capacity(rows.len()),
    };
    for row in rows {
        let produced = match (&row.source, &row.output) {
            (Some(source), Some(output)) if row.published && output.path != source.path => {
                Some(output)
            }
            _ => None,
        };
        if row.error.is_none() {
            report.before += row.before;
            report.after += row.output.as_ref().map_or(0, |o| o.after);
        }
        report.written |= produced.is_some();
        report.files.push(FileReport {
            input: row.input.display().to_string(),
            output: produced.map(|o| o.path.display().to_string()),
            published: row.published,
            before: row.before,
            after: row.output.as_ref().map_or(0, |o| o.after),
            info: row
                .output
                .as_ref()
                .map(|o| o.info.clone())
                .unwrap_or_default(),
            error: row.error.clone(),
        });
    }
    report
}

fn print(outcome: &Outcome, options: &Options) {
    let report = &outcome.report;
    if options.json {
        println!(
            "{}",
            serde_json::to_string_pretty(report).unwrap_or_default()
        );
        return;
    }
    if options.quiet {
        return;
    }
    let limits = &options.recipe.batch_limits;
    let width = report
        .files
        .iter()
        .map(|file| file.input.len())
        .max()
        .unwrap_or(0);
    for file in &report.files {
        match &file.error {
            Some(error) => eprintln!("rustyclipper: {}: {error}", file.input),
            None => println!(
                "{:<width$}  {:>9} -> {:>9}  {:>6}  {}",
                file.input,
                limits.display(file.before),
                limits.display(file.after),
                percent(file.before, file.after),
                file.output.as_deref().unwrap_or(if file.published {
                    "original kept"
                } else {
                    "not written"
                }),
            ),
        }
        if file.error.is_none() && !file.info.is_empty() && file.info != "Original kept" {
            println!("  {}", file.info);
        }
    }
    // A byte total over files that never reached disk would be a claim, not a fact.
    if outcome.failure.is_some() {
        return;
    }
    let count = report.files.len();
    let good = report.files.iter().filter(|f| f.error.is_none()).count();
    if good == 0 {
        return;
    }
    let delta = report.after as f64 - report.before as f64;
    let change = match delta.partial_cmp(&0.) {
        Some(Ordering::Less) => {
            format!("{:.1}% smaller", -100. * delta / report.before as f64)
        }
        Some(Ordering::Greater) => {
            format!("{:.1}% larger", 100. * delta / report.before as f64)
        }
        _ => "no change".into(),
    };
    println!(
        "{} file{} · {} -> {} bytes · {change}",
        if good == count {
            count.to_string()
        } else {
            format!("{good} of {count}")
        },
        if count == 1 { "" } else { "s" },
        commas(report.before),
        commas(report.after),
    );
}

fn percent(before: usize, after: usize) -> String {
    if before == 0 {
        return "0.0%".into();
    }
    format!(
        "{:+.1}%",
        100. * (after as f64 - before as f64) / before as f64
    )
}

fn commas(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

struct Options {
    files: Vec<PathBuf>,
    recipe: Recipe,
    json: bool,
    quiet: bool,
}

struct Args {
    tokens: Vec<(String, Option<String>)>,
    // Everything from the first `--` onwards is a file name, never a flag.
    files_from: usize,
    at: usize,
}

impl Args {
    fn new(args: &[String]) -> Self {
        let mut tokens = Vec::new();
        let mut files_from = usize::MAX;
        let mut it = args.iter();
        while let Some(arg) = it.next() {
            if arg == "--" {
                files_from = tokens.len();
                tokens.extend(it.by_ref().map(|a| (a.clone(), None)));
            } else if let Some((name, value)) = arg
                .split_once('=')
                .filter(|(name, _)| name.starts_with("--"))
            {
                tokens.push((name.to_string(), Some(value.to_string())));
            } else {
                tokens.push((arg.clone(), None));
            }
        }
        Self {
            tokens,
            files_from,
            at: 0,
        }
    }

    fn value(&mut self, inline: Option<String>, name: &str) -> Result<String, String> {
        if let Some(value) = inline {
            return Ok(value);
        }
        let value = self
            .tokens
            .get(self.at)
            .map(|(value, _)| value.clone())
            .ok_or_else(|| format!("{name} needs a value"))?;
        self.at += 1;
        Ok(value)
    }
}

fn parse(args: &[String]) -> Result<Option<Options>, String> {
    let mut args = Args::new(args);
    let mut options = Options {
        files: Vec::new(),
        recipe: Recipe {
            smart: true,
            allow_resize: true,
            ..Default::default()
        },
        json: false,
        quiet: false,
    };
    while args.at < args.tokens.len() {
        let (name, inline) = args.tokens[args.at].clone();
        let literal = args.at >= args.files_from;
        args.at += 1;
        if literal {
            options.files.push(PathBuf::from(name));
            continue;
        }
        match name.as_str() {
            "-h" | "--help" => return Ok(None),
            "--json" => options.json = true,
            "-q" | "--quiet" => options.quiet = true,
            "--strip" => options.recipe.strip = true,
            "--no-resize" => options.recipe.allow_resize = false,
            "--max-size" => {
                options.recipe.batch_limits.per_file = size(&args.value(inline, "--max-size")?)?;
            }
            "--total" => {
                options.recipe.batch_limits.total = size(&args.value(inline, "--total")?)?;
            }
            "--quality" => {
                options.recipe.quality = quality(&args.value(inline, "--quality")?)?;
            }
            "--format" => options.recipe.image = format(&args.value(inline, "--format")?)?,
            "--max-edge" => {
                options.recipe.max_edge = args
                    .value(inline, "--max-edge")?
                    .trim()
                    .parse()
                    .map_err(|_| "Not a pixel count".to_string())?;
            }
            "--out" => options.recipe.folder = PathBuf::from(args.value(inline, "--out")?),
            _ if name.starts_with('-') && name.len() > 1 => {
                return Err(format!("Unknown option {name}"));
            }
            _ => options.files.push(PathBuf::from(name)),
        }
    }
    if options.files.is_empty() {
        return Err("No files given".into());
    }
    // The worker only ever sees `target`, so the per-file cap has to be folded
    // into it the same way Settings::recipe does.
    options.recipe.target = options.recipe.batch_limits.each();
    Ok(Some(options))
}

fn size(text: &str) -> Result<usize, String> {
    let text = text.trim();
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (number, unit) = text.split_at(digits);
    let number: usize = number.parse().map_err(|_| format!("Not a size: {text}"))?;
    let scale = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1,
        "k" | "kb" => 1_000,
        "m" | "mb" => 1_000_000,
        "g" | "gb" => 1_000_000_000,
        "kib" => 1 << 10,
        "mib" => 1 << 20,
        "gib" => 1 << 30,
        _ => {
            return Err(format!(
                "Unknown unit in {text}. Use B, KB, MB, GB, KiB, MiB or GiB."
            ));
        }
    };
    number
        .checked_mul(scale)
        .ok_or_else(|| format!("Size too large: {text}"))
}

fn quality(text: &str) -> Result<Quality, String> {
    match text.to_ascii_lowercase().as_str() {
        "smart" => Ok(Quality::Smart),
        "lossless" => Ok(Quality::Lossless),
        "aggressive" => Ok(Quality::Aggressive),
        "high" => Ok(Quality::High),
        "balanced" => Ok(Quality::Balanced),
        "small" => Ok(Quality::Small),
        _ => Err(format!(
            "Unknown quality {text}. Use smart, lossless or aggressive."
        )),
    }
}

fn format(text: &str) -> Result<String, String> {
    let ext = text.trim().trim_start_matches('.').to_ascii_lowercase();
    match ext.as_str() {
        "jpeg" | "jpg" => Ok("jpg".into()),
        "png" | "heic" | "avif" | "webp" | "gif" => Ok(ext),
        _ => Err(format!(
            "Unknown format {text}. Use jpg, png, heic, avif, webp or gif."
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(args: &[&str]) -> Options {
        let owned: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        parse(&owned).unwrap().expect("options")
    }

    #[test]
    fn sizes_take_decimal_and_binary_units() {
        assert_eq!(size("2000000").unwrap(), 2_000_000);
        assert_eq!(size("2MB").unwrap(), 2_000_000);
        assert_eq!(size("500 kb").unwrap(), 500_000);
        assert_eq!(size("2MiB").unwrap(), 2_097_152);
        assert_eq!(size("0").unwrap(), 0);
        assert!(size("MB").is_err());
        assert!(size("2 furlongs").is_err());
    }

    #[test]
    fn per_file_cap_reaches_the_worker_as_target() {
        let o = parse_ok(&["--max-size", "1MB", "a.jpg"]);
        assert_eq!(o.recipe.batch_limits.per_file, 1_000_000);
        assert_eq!(o.recipe.target, 1_000_000);
        assert!(o.recipe.allow_resize && o.recipe.smart);
    }

    #[test]
    fn a_total_cap_leaves_target_alone() {
        let o = parse_ok(&["--total", "2MB", "a.jpg"]);
        assert_eq!(o.recipe.batch_limits.total, 2_000_000);
        assert_eq!(o.recipe.target, 0);
    }

    #[test]
    fn inline_values_and_double_dash_names() {
        let o = parse_ok(&["--quality=small", "--out=/tmp/x", "--", "--json"]);
        assert_eq!(o.recipe.quality, Quality::Small);
        assert_eq!(o.recipe.folder, PathBuf::from("/tmp/x"));
        assert_eq!(o.files, [PathBuf::from("--json")]);
        assert!(!o.json);
    }

    #[test]
    fn bad_arguments_are_refused() {
        let owned = |args: &[&str]| -> Vec<String> { args.iter().map(|s| s.to_string()).collect() };
        assert!(parse(&owned(&["--max-size"])).is_err());
        assert!(parse(&owned(&["--nope", "a.jpg"])).is_err());
        assert!(parse(&owned(&["--quality", "huge", "a.jpg"])).is_err());
        assert!(parse(&owned(&["--format", "mp4", "a.jpg"])).is_err());
        assert!(parse(&owned(&[])).is_err());
        assert!(parse(&owned(&["--help"])).unwrap().is_none());
    }

    #[test]
    fn thousands_get_separators() {
        assert_eq!(commas(0), "0");
        assert_eq!(commas(999), "999");
        assert_eq!(commas(1_655_068), "1,655,068");
    }
}
