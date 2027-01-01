use super::*;
use serde_json::Value;
use std::{collections::HashSet, io::Write};

pub fn channel(input: &str) -> Option<String> {
    let s = input.trim();
    if s.starts_with('@') {
        return channel(&format!("youtube.com/{s}"));
    }
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let (host, path) = s.split_once('/')?;
    if !matches!(
        host.to_ascii_lowercase().as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com"
    ) {
        return None;
    }
    let mut parts = path
        .split(['?', '#'])
        .next()?
        .trim_end_matches('/')
        .split('/');
    let first = parts.next()?;
    let (prefix, name) = if let Some(h) = first.strip_prefix('@') {
        ("@", h)
    } else {
        (
            match first {
                "channel" => "channel/",
                "user" => "user/",
                "c" => "c/",
                _ => return None,
            },
            parts.next()?,
        )
    };
    if let Some(tab) = parts.next() {
        if !matches!(
            tab,
            "videos"
                | "shorts"
                | "streams"
                | "featured"
                | "about"
                | "playlists"
                | "community"
                | "posts"
                | "live"
        ) || parts.next().is_some()
        {
            return None;
        }
    }
    let mut bytes = Vec::new();
    let mut chars = name.bytes();
    while let Some(c) = chars.next() {
        bytes.push(if c == b'%' {
            let a = (chars.next()? as char).to_digit(16)?;
            let b = (chars.next()? as char).to_digit(16)?;
            (16 * a + b) as u8
        } else {
            c
        });
    }
    let name = String::from_utf8(bytes).ok()?;
    if name.len() > 180
        || !name.chars().any(char::is_alphanumeric)
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || "_.-·".contains(c))
    {
        return None;
    }
    Some(format!("https://www.youtube.com/{prefix}{name}"))
}

fn plain(data: &[u8]) -> R<String> {
    let json: Value = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    let events = json["events"].as_array().ok_or("Invalid caption data")?;
    let mut lines = Vec::new();
    for event in events {
        if let Some(segs) = event["segs"].as_array() {
            let line: String = segs.iter().filter_map(|s| s["utf8"].as_str()).collect();
            let clean = line.split_whitespace().collect::<Vec<_>>().join(" ");
            if !clean.is_empty() {
                lines.push(clean)
            }
        }
    }
    if lines.is_empty() {
        return Err("Empty captions".into());
    }
    Ok(lines.join("\r\n"))
}

pub(super) fn prefer_ipv4<T>(mut attempt: impl FnMut(bool) -> R<T>) -> R<T> {
    match attempt(true) {
        Err(e) if !limited(&e) && !CANCEL.load(SeqCst) && !e.contains("No supported captions") => {
            attempt(false)
        }
        result => result,
    }
}
// Use a single chronological uploads playlist across videos, Shorts and streams.
fn uploads(tools: &Tools, channel: &str, ipv4: bool) -> R<String> {
    let mut cmd = tools.youtube();
    if ipv4 {
        cmd.arg("--force-ipv4");
    }
    let mut result = None;
    execute(
        cmd.args([
            "--yes-playlist",
            "--flat-playlist",
            "--playlist-end",
            "1",
            "--print",
            "playlist:channel_id",
            channel,
        ]),
        |id| {
            if id.len() == 24
                && id.starts_with("UC")
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            {
                result = Some(format!(
                    "https://www.youtube.com/playlist?list=UU{}",
                    &id[2..]
                ));
            }
        },
    )?;
    result.ok_or_else(|| "Could not find this channel’s uploads playlist.".into())
}

fn list(tools: &Tools, channel: &str, limit: Option<u64>) -> R<Vec<String>> {
    prefer_ipv4(|ipv4| {
        let mut cmd = tools.youtube();
        if ipv4 {
            cmd.arg("--force-ipv4");
        }
        cmd.args(["--yes-playlist", "--flat-playlist", "--print", "id"]);
        let source = if let Some(n) = limit {
            cmd.arg("--playlist-end").arg(n.to_string());
            uploads(tools, channel, ipv4)?
        } else {
            channel.to_owned()
        };
        // Preserve playlist positions here. The scanner deduplicates across progressively larger windows.
        let mut ids = Vec::new();
        execute(cmd.arg(source), |id| {
            if limit.is_none_or(|n| ids.len() < n as usize)
                && id.len() == 11
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            {
                ids.push(id.to_owned());
            }
        })?;
        if ids.is_empty() {
            return Err("No accessible videos found on this channel.".into());
        }
        Ok(ids)
    })
}

pub fn folder(channel: &str, base: &Path) -> PathBuf {
    let slug = channel
        .trim_start_matches("https://www.youtube.com/")
        .replace('/', "-");
    base.join(format!("Transcripts - {slug}"))
}

pub fn download(tools: &Tools, channel: &str, base: &Path, limit: Option<u64>) -> R<String> {
    let dir = folder(channel, base);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    status("Listing channel videos, Shorts and archived streams…");
    scan(
        &dir,
        limit,
        |end| list(tools, channel, end),
        |ids, path, original| fetch(tools, ids, path, original),
    )
}

fn fetch(tools: &Tools, ids: &[&str], tmp: &Path, original: bool) -> R<()> {
    prefer_ipv4(|ipv4| {
        let mut cmd = tools.youtube();
        if ipv4 {
            cmd.arg("--force-ipv4");
        }
        cmd.current_dir(tmp).args([
            "--skip-download",
            "--no-simulate",
            "--ignore-no-formats-error",
            "--write-subs",
            "--write-auto-subs",
            "--sub-format",
            "json3",
            "--quiet",
            "--no-progress",
            "--sleep-requests",
            "0",
            "--sleep-subtitles",
            "0",
            "--abort-on-error",
            "--print-to-file",
            "after_video:%(.{id,title})j",
            "%(id)s.meta",
            "-o",
            "%(id)s.%(ext)s",
        ]);
        if original {
            cmd.args([
                "--sub-langs",
                "en-orig",
                "--extractor-args",
                "youtube:skip=hls,dash;player_skip=js",
            ]);
        }
        for id in ids {
            cmd.arg(format!("https://www.youtube.com/watch?v={id}"));
        }
        execute(&mut cmd, |_| {})
    })
}

fn save(tmp: &Path, id: &str, dir: &Path) -> R<bool> {
    let prefix = format!("{id}.");
    for entry in fs::read_dir(tmp).map_err(|e| e.to_string())? {
        let file = entry.map_err(|e| e.to_string())?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        if !name.starts_with(&prefix) || !name.ends_with(".json3") {
            continue;
        }
        let body = plain(&fs::read(file.path()).map_err(|e| e.to_string())?)?;
        let meta = fs::read(tmp.join(format!("{id}.meta")))
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let title = meta
            .as_ref()
            .and_then(|m| m["title"].as_str())
            .unwrap_or(id);
        let safe: String = title
            .chars()
            .take(65)
            .map(|c| {
                if c.is_control() || "<>:\"/\\|?*".contains(c) {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let dest = dir.join(format!("Video - {} [{id}].txt", safe.trim()));
        let staged = tmp.join("ready.txt");
        fs::write(
            &staged,
            format!("{title}\r\nhttps://www.youtube.com/watch?v={id}\r\n\r\n{body}\r\n"),
        )
        .and_then(|_| fs::rename(staged, &dest))
        .map_err(|e| e.to_string())?;
        remember_path(dest);
        notify(json!({"saved":title}));
        return Ok(true);
    }
    Ok(false)
}

fn limited(s: &str) -> bool {
    s.contains("HTTP Error 429") || s.contains("Too Many Requests") || s.contains("HTTP 429")
}
#[cfg(test)]
fn batch(tools: &Tools, ids: &[String], dir: &Path) -> R<String> {
    scan(
        dir,
        None,
        |_| Ok(ids.to_vec()),
        |ids, path, original| fetch(tools, ids, path, original),
    )
}

fn scan(
    dir: &Path,
    target: Option<u64>,
    mut listing: impl FnMut(Option<u64>) -> R<Vec<String>>,
    fetch_group: impl Fn(&[&str], &Path, bool) -> R<()> + Sync,
) -> R<String> {
    scan_inner(dir, target, &mut listing, &fetch_group).map_err(|e| e.to_string())
}

// Each finite job owns a journal inside this channel's output directory.
// '+' is a committed TXT and '-' is a confirmed absence of captions.
// Never mark cancelled or throttled requests as missing.
fn journal(dir: &Path, goal: u64) -> PathBuf {
    dir.join(".quendudock-jobs").join(format!("{goal}.log"))
}

fn read_job(path: &Path) -> std::io::Result<(HashSet<String>, HashSet<String>)> {
    let mut saved = HashSet::new();
    let mut skipped = HashSet::new();
    for line in fs::read_to_string(path)?.lines() {
        if let Some(id) = line.strip_prefix('+') {
            saved.insert(id.to_owned());
        }
        if let Some(id) = line.strip_prefix('-') {
            skipped.insert(id.to_owned());
        }
    }
    Ok((saved, skipped))
}

pub fn unfinished(dir: &Path) -> Vec<(u64, u64)> {
    let mut jobs = Vec::new();
    if let Ok(entries) = fs::read_dir(dir.join(".quendudock-jobs")) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(goal) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse::<u32>().ok())
                .map(u64::from)
            else {
                continue;
            };
            if goal == 0 || path != journal(dir, goal) {
                continue;
            }
            if let Ok((saved, _)) = read_job(&path) {
                let count = saved.len() as u64;
                if count < goal {
                    jobs.push((
                        entry.metadata().and_then(|m| m.modified()).ok(),
                        (goal, count),
                    ));
                }
            }
        }
    }
    jobs.sort_by_key(|j| std::cmp::Reverse(j.0));
    jobs.into_iter().map(|j| j.1).collect()
}

fn scan_inner(
    dir: &Path,
    target: Option<u64>,
    listing: &mut impl FnMut(Option<u64>) -> R<Vec<String>>,
    fetch_group: &(impl Fn(&[&str], &Path, bool) -> R<()> + Sync),
) -> std::io::Result<String> {
    let mut completed = HashSet::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        if let Some((_, id)) = name
            .to_string_lossy()
            .strip_suffix("].txt")
            .and_then(|s| s.rsplit_once(" ["))
        {
            if entry.file_type()?.is_file() && entry.metadata()?.len() > 0 {
                completed.insert(id.to_owned());
            }
        }
    }
    let mut report = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("report.log"))?;
    let mut seen = HashSet::new();
    let (mut saved, mut missing, mut failed, mut existing) = (0u64, 0u64, 0u64, 0u64);
    let goal = target.unwrap_or(u64::MAX);
    let mut job = None;
    if let Some(n) = target {
        let path = journal(dir, n);
        fs::create_dir_all(path.parent().unwrap())?;
        if path.try_exists()? {
            let (mut prior, skipped) = read_job(&path)?;
            prior.retain(|id| completed.contains(id));
            if prior.len() as u64 >= n {
                fs::remove_file(&path)?;
            } else {
                saved = prior.len() as u64;
                missing = skipped.len() as u64;
                seen.extend(prior.iter().cloned());
                seen.extend(skipped.iter().cloned());
                // Reconcile any files removed since the previous run.
                let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
                for id in prior {
                    writeln!(tmp, "+{id}")?;
                }
                for id in skipped {
                    writeln!(tmp, "-{id}")?;
                }
                tmp.persist(&path).map_err(|e| e.error)?;
            }
        }
        job = Some(
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?,
        );
    }
    let mut end = target.map(|n| n.clamp(50, 500));
    let progress = |n: u64| match target {
        Some(t) => format!("{n} of {t} saved"),
        None => format!("{n} saved"),
    };
    writeln!(report, "\nChannel scan • {}", progress(saved))?;
    let report_progress = |count: u64| {
        if let Some(target) = target {
            notify(json!({"transcriptProgress": 100.0 * count as f64 / target as f64}));
        }
    };
    report_progress(saved);
    while saved < goal {
        if CANCEL.load(SeqCst) {
            return Ok(format!("Cancelled • {}", progress(saved)));
        }
        status(&format!("{} • Looking for older uploads…", progress(saved)));
        let ids = match listing(end) {
            Ok(ids) => ids,
            Err(_) if CANCEL.load(SeqCst) => return Ok(format!("Cancelled • {}", progress(saved))),
            Err(e) => {
                writeln!(report, "Listing stopped: {e}")?;
                return Err(std::io::Error::other(format!("{} • {e}", progress(saved))));
            }
        };
        let mut candidates = ids
            .iter()
            .map(String::as_str)
            .filter(|id| seen.insert((*id).to_owned()));
        // Finish all caption fallbacks for newer uploads before considering older ones.
        // Never start more candidates than there are files left to save.
        while saved < goal {
            let mut pending: Vec<_> = candidates
                .by_ref()
                .filter(|id| {
                    if completed.contains(*id) {
                        existing += 1;
                        false
                    } else {
                        true
                    }
                })
                .take((goal - saved).min(8) as usize)
                .collect();
            if pending.is_empty() {
                break;
            }
            // Prefer original English speech, then auto-select for unmatched videos.
            // Isolate items left unprocessed by a failed group on the last pass.
            for (original, width) in [(true, 4), (false, 4), (false, 1)] {
                let mut fallback = Vec::new();
                for group in pending.chunks(2 * width) {
                    if CANCEL.load(SeqCst) {
                        return Ok(format!("Cancelled • {}", progress(saved)));
                    }
                    let stage = if original {
                        "Original captions"
                    } else {
                        "Other captions"
                    };
                    status(&format!(
                        "{} • {stage} • {missing} without captions • {existing} already saved",
                        progress(saved)
                    ));
                    let tmp = dir.join(format!(".qd-{}-{}", std::process::id(), group[0]));
                    fs::create_dir(&tmp)?;
                    let results = thread::scope(|scope| {
                        let jobs = group
                            .chunks(width)
                            .map(|chunk| {
                                let path = tmp.join(chunk[0]);
                                scope.spawn(move || {
                                    let result = fs::create_dir(&path)
                                        .map_err(|e| e.to_string())
                                        .and_then(|_| fetch_group(chunk, &path, original));
                                    (chunk, path, result)
                                })
                            })
                            .collect::<Vec<_>>();
                        jobs.into_iter()
                            .map(|j| j.join().unwrap())
                            .collect::<Vec<_>>()
                    });
                    let mut throttle = false;
                    for (chunk, path, result) in results {
                        if let Err(e) = &result {
                            throttle |= limited(e);
                            writeln!(report, "Group {}: {e}", chunk.join(", "))?;
                        }
                        for &id in chunk {
                            if CANCEL.load(SeqCst) {
                                break;
                            }
                            let aborted =
                                result.is_err() && !path.join(format!("{id}.meta")).is_file();
                            match save(&path, id, dir) {
                                Ok(true) => {
                                    if let Some(file) = &mut job {
                                        writeln!(file, "+{id}")?;
                                    }
                                    saved += 1;
                                    report_progress(saved);
                                    status(&progress(saved));
                                }
                                Err(e) => {
                                    failed += 1;
                                    writeln!(report, "{id}  {e}")?
                                }
                                Ok(false) if original || (aborted && width > 1) => {
                                    fallback.push(id)
                                }
                                Ok(false) if aborted => {
                                    failed += 1;
                                    writeln!(report, "{id}  Download failed")?
                                }
                                Ok(false) => {
                                    if result.is_ok() {
                                        if let Some(file) = &mut job {
                                            writeln!(file, "-{id}")?;
                                        }
                                    }
                                    missing += 1;
                                    writeln!(report, "{id}  No captions")?
                                }
                            }
                        }
                    }
                    let _ = fs::remove_dir_all(&tmp);
                    if saved >= goal {
                        break;
                    }
                    if throttle {
                        return Ok(format!(
                            "{} • YouTube limited requests. Try again later.",
                            progress(saved)
                        ));
                    }
                    if CANCEL.load(SeqCst) {
                        return Ok(format!("Cancelled • {}", progress(saved)));
                    }
                }
                pending = fallback;
            }
        }
        match end {
            Some(n) if saved < goal && ids.len() as u64 >= n => end = n.checked_mul(2),
            _ => break,
        }
    }
    drop(job);
    if let Some(n) = target {
        if saved >= goal || failed == 0 {
            fs::remove_file(journal(dir, n))?;
        }
    }
    let reason = if target.is_some() && saved < goal {
        " • End of channel"
    } else {
        ""
    };
    let summary = format!(
        "{}{reason} • {existing} already saved • {missing} without captions • {failed} failed",
        progress(saved)
    );
    writeln!(report, "{summary}")?;
    Ok(summary)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn channels() {
        for (input, root) in [
            ("youtube.com/@Example/shorts?si=id", "@Example"),
            (
                "https://m.youtube.com/channel/UCabc/videos/",
                "channel/UCabc",
            ),
            ("www.youtube.com/c/foo", "c/foo"),
            ("youtube.com/user/bar/streams", "user/bar"),
            ("youtube.com/@%C3%A9", "@é"),
        ] {
            assert_eq!(
                channel(input),
                Some(format!("https://www.youtube.com/{root}"))
            )
        }
        for bad in [
            "youtube.com.evil/@x",
            "youtube.com/watch?v=abcdefghijk",
            "youtube.com/shorts/abcdefghijk",
            "youtube.com/@x/%2f",
            "youtube.com/@%2f",
            "youtube.com/c/..",
            "youtube.com/@",
        ] {
            assert_eq!(channel(bad), None)
        }
    }
    #[test]
    fn output_and_limits() {
        assert_eq!(
            folder("https://www.youtube.com/@Example", Path::new("base")),
            Path::new("base").join("Transcripts - @Example")
        );
        assert!(limited("HTTP Error 429: Too Many Requests"));
        assert!(!limited("video abc429XYZ unavailable"));
    }
    #[test]
    fn save_and_resume() {
        let dir = std::env::temp_dir().join(format!("qd-offline-{}", std::process::id()));
        let tmp = dir.join("tmp");
        fs::create_dir(&dir).unwrap();
        fs::create_dir(&tmp).unwrap();
        let id = "abcdefghijk";
        fs::write(
            tmp.join(format!("{id}.meta")),
            r#"{"title":"Test: title?"}"#,
        )
        .unwrap();
        fs::write(
            tmp.join(format!("{id}.en-orig.json3")),
            br#"{"events":[{"segs":[{"utf8":"caption"}]}]}"#,
        )
        .unwrap();
        assert!(!save(&tmp, "otherid1234", &dir).unwrap());
        assert!(save(&tmp, id, &dir).unwrap());
        let file = dir.join("Video - Test_ title_ [abcdefghijk].txt");
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains(
            "Test: title?\r\nhttps://www.youtube.com/watch?v=abcdefghijk\r\n\r\ncaption"
        ));
        let tools = Tools {
            yt: PathBuf::new(),
            ff: PathBuf::new(),
            node: PathBuf::new(),
        };
        assert!(batch(&tools, &[id.to_owned()], &dir)
            .unwrap()
            .contains("1 already saved"));
        assert_eq!(text, fs::read_to_string(file).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn resume_after_24_saves_only_13_more() {
        exercise_interruption(false);
    }
    #[test]
    #[ignore = "Run separately because cancellation is process-wide"]
    fn manual_cancel_resume_24_of_37() {
        exercise_interruption(true);
    }
    fn exercise_interruption(cancel: bool) {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let listing = |_| Ok((0..50).map(|i| format!("{i:011}")).collect());
        let make = |ids: &[&str], path: &Path| {
            for id in ids {
                fs::write(
                    path.join(format!("{id}.en.json3")),
                    br#"{"events":[{"segs":[{"utf8":"caption"}]}]}"#,
                )
                .unwrap();
            }
        };
        let stopped = scan(dir, Some(37), listing, |ids, path, _| {
            if ids[0].parse::<usize>().unwrap() >= 24 {
                if cancel {
                    CANCEL.store(true, SeqCst);
                    return Err("Cancelled".into());
                }
                return Err("HTTP Error 429".into());
            }
            make(ids, path);
            Ok(())
        })
        .unwrap();
        if cancel {
            CANCEL.store(false, SeqCst);
            assert!(stopped.starts_with("Cancelled"), "{stopped}");
        }
        assert!(stopped.contains("24 of 37 saved"), "{stopped}");
        assert_eq!(unfinished(dir), vec![(37, 24)]);
        let resumed = scan(dir, Some(37), listing, |ids, path, _| {
            assert!(ids
                .iter()
                .all(|id| (24..37).contains(&id.parse::<usize>().unwrap())));
            make(ids, path);
            Ok(())
        })
        .unwrap();
        assert!(resumed.starts_with("37 of 37 saved"), "{resumed}");
        assert!(unfinished(dir).is_empty());
        assert_eq!(
            fs::read_dir(dir)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|s| s == "txt"))
                .count(),
            37
        );
    }
    #[test]
    fn target_counts_new_files_across_windows() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let first = dir.join("Previous [00000000001].txt");
        fs::write(&first, "keep me").unwrap();
        let mut windows = Vec::new();
        let result = scan(
            dir,
            Some(37),
            |end| {
                let n = end.unwrap();
                windows.push(n);
                Ok((0..n).map(|i| format!("{i:011}")).collect())
            },
            |ids, path, original| {
                for id in ids {
                    let i = id.parse::<usize>().unwrap();
                    assert!(i <= 56 && i != 1);
                    // No captions on every third video. Others need a fallback language.
                    if i % 3 != 0 && (!original || i % 2 == 0) {
                        fs::write(
                            path.join(format!("{id}.en.json3")),
                            br#"{"events":[{"segs":[{"utf8":"caption"}]}]}"#,
                        )
                        .unwrap();
                    }
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(windows, [50, 100]);
        assert!(result.starts_with("37 of 37 saved"), "{result}");
        assert!(result.contains("19 without captions"));
        assert_eq!(fs::read_to_string(first).unwrap(), "keep me");
        let files = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|f| f.file_name().to_string_lossy().starts_with("Video -"))
            .count();
        assert_eq!(files, 37);
        for i in 2..=56 {
            assert_eq!(
                dir.join(format!("Video - {i:011} [{i:011}].txt")).exists(),
                i % 3 != 0
            );
        }
    }

    #[test]
    fn short_channel_reports_partial_count() {
        let tmp = tempfile::tempdir().unwrap();
        let result = scan(
            tmp.path(),
            Some(37),
            |_| Ok(vec!["a".into(), "a".into(), "b".into()]),
            |_, path, _| {
                fs::write(
                    path.join("a.en.json3"),
                    br#"{"events":[{"segs":[{"utf8":"caption"}]}]}"#,
                )
                .unwrap();
                Ok(())
            },
        )
        .unwrap();
        assert!(
            result.starts_with("1 of 37 saved • End of channel"),
            "{result}"
        );
        assert!(result.contains("1 without captions"));
    }

    #[test]
    fn rate_limit_stops_scan() {
        let tmp = tempfile::tempdir().unwrap();
        let result = scan(
            tmp.path(),
            Some(37),
            |_| Ok(vec!["a".into()]),
            |_, _, _| Err("HTTP Error 429".into()),
        )
        .unwrap();
        assert!(
            result.starts_with("0 of 37 saved • YouTube limited"),
            "{result}"
        );
    }

    #[test]
    fn captions() {
        assert_eq!(plain(br#"{"events":[{},{"segs":[{"utf8":"Hello"},{"utf8":" world!"}]},{"segs":[{"utf8":"\n"}]},{"segs":[{"utf8":"Yes\nagain"}]}]}"#).unwrap(),"Hello world!\r\nYes again");
        assert!(plain(br#"{"events":[]}"#).is_err());
    }
    #[test]
    #[ignore = "Uses public YouTube and local tools"]
    fn live_upload_limit() {
        let tools = Tools::find(false).unwrap();
        assert_eq!(
            list(&tools, "https://www.youtube.com/@YouTube", Some(37))
                .unwrap()
                .len(),
            37
        );
    }

    #[test]
    #[ignore = "Uses public YouTube and local tools"]
    fn live_captions() {
        let tools = Tools::find(false).unwrap();
        let ids = list(&tools, "https://www.youtube.com/@YouTube", Some(3)).unwrap();
        assert!(!ids.is_empty());
        let dir = std::env::temp_dir().join(format!("qd-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let videos = ["UF8uR6Z6KLc".to_owned(), "aqz-KE-bpKQ".to_owned()];
        let result = batch(&tools, &videos, &dir).unwrap();
        println!("{result}");
        assert!(
            fs::read_to_string(
                fs::read_dir(&dir)
                    .unwrap()
                    .flatten()
                    .find(|f| f
                        .file_name()
                        .to_string_lossy()
                        .ends_with("[UF8uR6Z6KLc].txt"))
                    .unwrap()
                    .path()
            )
            .unwrap()
            .len()
                > 1000
        );
        assert!(batch(&tools, &videos[..1], &dir)
            .unwrap()
            .contains("1 already saved"));
        fs::remove_dir_all(dir).unwrap();
    }
}
