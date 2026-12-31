use super::*;
use serde_json::Value;
use std::{collections::HashSet, io::Write};

pub fn channel(input: &str) -> Option<String> {
    let s = input.trim();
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

fn list(tools: &Tools, channel: &str, limit: Option<&str>) -> R<Vec<String>> {
    let mut cmd = tools.youtube();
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
}

fn caption(tools: &Tools, id: &str, tmp: &Path) -> R<Option<String>> {
    let link = format!("https://www.youtube.com/watch?v={id}");
    let mut title = String::new();
    execute(
        tools.youtube().current_dir(tmp).args([
            "--skip-download",
            "--no-simulate",
            "--ignore-no-formats-error",
            "--write-subs",
            "--write-auto-subs",
            "--sub-format",
            "json3",
            "--extractor-args",
            "youtube:skip=translated_subs",
            "--print",
            "%(title)j",
            "-o",
            "caption.%(ext)s",
            &link,
        ]),
        |line| {
            if let Ok(t) = serde_json::from_str::<String>(line) {
                title = t
            }
        },
    )?;
    for entry in fs::read_dir(tmp).map_err(|e| e.to_string())? {
        let file = entry.map_err(|e| e.to_string())?.path();
        if file.extension().is_some_and(|x| x == "json3") {
            let body = plain(&fs::read(file).map_err(|e| e.to_string())?)?;
            return Ok(Some(format!("{title}\r\n{link}\r\n\r\n{body}\r\n")));
        }
    }
    Ok(None)
}

pub fn download(tools: &Tools, channel: &str, base: &Path) -> R<String> {
    status("Listing channel videos, Shorts and archived streams…");
    let ids = list(tools, channel, None)?;
    let slug = channel
        .trim_start_matches("https://www.youtube.com/")
        .replace('/', "-");
    let dir = base.join(format!("Transcripts - {slug}"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    batch(tools, &ids, &dir).map_err(|e| e.to_string())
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
    let (mut saved, mut existing, mut missing, mut failed) = (0, 0, 0, 0);
    for (i, id) in ids.iter().enumerate() {
        if CANCEL.load(SeqCst) {
            return Ok(format!(
                "Cancelled • {saved} new transcripts saved. Run again to resume."
            ));
        }

        if completed.contains(id) {
            existing += 1;
            continue;
        }
        status(&format!(
            "Transcript {} of {}   •   {saved} saved   •   {} skipped",
            i + 1,
            ids.len(),
            existing + missing + failed
        ));
        let tmp = dir.join(format!(".qd-{}-{id}", std::process::id()));
        fs::create_dir(&tmp)?;
        let result = caption(tools, id, &tmp);
        let write = if let Ok(Some(body)) = &result {
            let title: String = body
                .lines()
                .next()
                .unwrap_or("")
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
            let dest = dir.join(format!("Video - {} [{id}].txt", title.trim()));
            let staging = tmp.join("ready.txt");
            fs::write(&staging, body).and_then(|_| fs::rename(staging, &dest))
        } else {
            Ok(())
        };
        let _ = fs::remove_dir_all(&tmp);
        write?;
        match result {
            Ok(Some(_)) => saved += 1,
            Ok(None) => {
                missing += 1;
                writeln!(report, "{id}  No captions")?
            }
            Err(_) if CANCEL.load(SeqCst) => {
                return Ok(format!(
                    "Cancelled • {saved} new transcripts saved. Run again to resume."
                ))
            }
            Err(e) => {
                failed += 1;
                writeln!(report, "{id}  {e}")?;
                if e.contains("429") || e.contains("Too Many Requests") {
                    return Ok(format!(
                        "YouTube rate limit • {saved} saved. Try again later to resume."
                    ));
                }
            }
        }
    }
    Ok(format!("{saved} saved  •  {existing} already saved  •  {missing} without captions  •  {failed} failed\nSee report.log in the channel folder for skipped videos."))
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
