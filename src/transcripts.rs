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
fn list(tools: &Tools, channel: &str, limit: Option<&str>) -> R<Vec<String>> {
    prefer_ipv4(|ipv4| {
        let mut cmd = tools.youtube();
        if ipv4 {
            cmd.arg("--force-ipv4");
        }
        cmd.args(["--yes-playlist", "--flat-playlist", "--print", "id"]);
        if let Some(n) = limit {
            cmd.args(["--playlist-end", n]);
        }
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        execute(cmd.arg(channel), |id| {
            if id.len() == 11
                && id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                && seen.insert(id.to_owned())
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

pub fn download(tools: &Tools, channel: &str, base: &Path) -> R<String> {
    let dir = folder(channel, base);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    status("Listing channel videos, Shorts and archived streams…");
    let ids = list(tools, channel, None)?;
    batch(tools, &ids, &dir).map_err(|e| e.to_string())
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
        .and_then(|_| fs::rename(staged, dest))
        .map_err(|e| e.to_string())?;
        notify(json!({"saved":title}));
        return Ok(true);
    }
    Ok(false)
}

fn limited(s: &str) -> bool {
    s.contains("HTTP Error 429") || s.contains("Too Many Requests") || s.contains("HTTP 429")
}
fn batch(tools: &Tools, ids: &[String], dir: &Path) -> std::io::Result<String> {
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
    writeln!(report, "\nChannel scan: {} videos", ids.len())?;
    let mut pending: Vec<&str> = ids
        .iter()
        .map(String::as_str)
        .filter(|id| !completed.contains(*id))
        .collect();
    let existing = ids.len() - pending.len();
    let (mut saved, mut missing, mut failed) = (0, 0, 0);
    // Prefer original English speech, then auto-select for unmatched videos.
    // Isolate items left unprocessed by a failed group on the last pass.
    for (original, width) in [(true, 4), (false, 4), (false, 1)] {
        let mut fallback = Vec::new();
        for (i, group) in pending.chunks(2 * width).enumerate() {
            if CANCEL.load(SeqCst) {
                return Ok(format!("Cancelled • {saved} saved. Run again to resume."));
            }
            let stage = if original {
                "Original captions"
            } else {
                "Other captions"
            };
            status(&format!(
                "{stage}   •   Checking {}–{} of {}   •   {} saved",
                i * 2 * width + 1,
                i * 2 * width + group.len(),
                pending.len(),
                existing + saved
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
                                .and_then(|_| fetch(tools, chunk, &path, original));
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
                    let aborted = result.is_err() && !path.join(format!("{id}.meta")).is_file();
                    match save(&path, id, dir) {
                        Ok(true) => saved += 1,
                        Err(e) => {
                            failed += 1;
                            writeln!(report, "{id}  {e}")?
                        }
                        Ok(false) if original || (aborted && width > 1) => fallback.push(id),
                        Ok(false) if aborted => {
                            failed += 1;
                            writeln!(report, "{id}  Download failed")?
                        }
                        Ok(false) => {
                            missing += 1;
                            writeln!(report, "{id}  No captions")?
                        }
                    }
                }
            }
            let _ = fs::remove_dir_all(&tmp);
            if throttle {
                return Ok(format!(
                    "YouTube limited requests. {} files saved. Try again later to resume.",
                    existing + saved
                ));
            }
            if CANCEL.load(SeqCst) {
                return Ok(format!("Cancelled • {saved} saved. Run again to resume."));
            }
        }
        pending = fallback;
    }
    Ok(format!("{saved} saved  •  {existing} already saved  •  {missing} without captions  •  {failed} failed\nOpen folder to view transcripts and report.log."))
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
    fn captions() {
        assert_eq!(plain(br#"{"events":[{},{"segs":[{"utf8":"Hello"},{"utf8":" world!"}]},{"segs":[{"utf8":"\n"}]},{"segs":[{"utf8":"Yes\nagain"}]}]}"#).unwrap(),"Hello world!\r\nYes again");
        assert!(plain(br#"{"events":[]}"#).is_err());
    }
    #[test]
    #[ignore = "Uses public YouTube and local tools"]
    fn live_captions() {
        let tools = Tools::find(false).unwrap();
        let ids = list(&tools, "https://www.youtube.com/@YouTube", Some("3")).unwrap();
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
