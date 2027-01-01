use super::*;
use std::io::{Seek, Write};
use tempfile::NamedTempFile;
use zip::{write::SimpleFileOptions, ZipWriter};

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn save(file: NamedTempFile, base: &Path, stem: &str, ext: &str) -> R<String> {
    let mut file = file;
    for i in 0..10000 {
        if CANCEL.load(SeqCst) {
            return Err("Cancelled".into());
        }
        let name = if i == 0 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        match file.persist_noclobber(base.join(&name)) {
            Ok(_) => {
                remember_path(base.join(&name));
                return Ok(name);
            }
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => file = e.file,
            Err(e) => return Err(err(e)),
        }
    }
    Err("Choose another destination.".into())
}
pub fn frame(
    ffmpeg: &Path,
    source: &FrameSource,
    base: &Path,
    ms: u64,
    min_resolution: u64,
) -> R<(String, u32, u32)> {
    let mut ff = command(ffmpeg);
    source.configure(&mut ff)?;
    #[cfg(unix)]
    if !source.hls {
        let relay=crate::ranges::serve(source.url.clone(),source.headers.clone()).map_err(err)?;
        return render_frame(&mut ff, std::ffi::OsStr::new(&relay.url),base,ms,min_resolution)
    }
    render_frame(
        &mut ff,
        std::ffi::OsStr::new(&source.url),
        base,
        ms,
        min_resolution,
    )
}

pub(super) fn render_frame(
    ff: &mut Command,
    source: &std::ffi::OsStr,
    base: &Path,
    ms: u64,
    min_resolution: u64,
) -> R<(String, u32, u32)> {
    fs::create_dir_all(base).map_err(err)?;
    let png = NamedTempFile::new_in(base).map_err(err)?;
    // The displayed frame begins at or before the playhead. Reverse a short
    // decoded interval to take its last frame, including on variable-rate video.
    let start = ms.saturating_sub(350);
    let span = ms - start;
    let filter = format!("settb=AVTB,trim=end_pts={},reverse", span * 1000 + 1);
    execute(
        ff.args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-ss",
            ])
            .arg(format!("{:.3}", start as f64 / 1000.))
            .args(["-threads", "2", "-t", "0.6", "-i"])
            .arg(source)
            .args([
                "-map",
                "0:v:0",
                "-an",
                "-vf",
                &filter,
                "-frames:v",
                "1",
                "-c:v",
                "png",
                "-f",
                "image2",
                "-update",
                "1",
            ])
            .arg(png.path()),
        |_| {},
    ).map_err(|e| if CANCEL.load(SeqCst) { e } else {
        "Could not read the selected frame at full resolution. Try another position or refresh the link.".to_owned()
    })?;
    if png.as_file().metadata().map_err(err)?.len() == 0 {
        return Err("No frame found at that time. Try a nearby position.".into());
    }
    let mut header = [0u8; 24];
    fs::File::open(png.path())
        .and_then(|mut f| f.read_exact(&mut header))
        .map_err(err)?;
    if &header[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("Invalid frame image.".into());
    }
    let width = u32::from_be_bytes(header[16..20].try_into().unwrap());
    let height = u32::from_be_bytes(header[20..24].try_into().unwrap());
    if u64::from(width.min(height)) < min_resolution {
        return Err(format!("Expected at least {min_resolution}p but received {width} × {height}. Check the link again."));
    }
    let stem = format!(
        "Frame - {:02}-{:02}-{:02}.{:03}",
        ms / 3600000,
        ms / 60000 % 60,
        ms / 1000 % 60,
        ms % 1000
    );
    Ok((save(png, base, &stem, "png")?, width, height))
}

fn archive_entry<W: Write + Seek>(zip: &mut ZipWriter<W>, name: &str, data: &[u8]) -> R<()> {
    zip.start_file(
        name,
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored),
    )
    .map_err(err)?;
    zip.write_all(data).map_err(err)
}
fn word(file: &mut fs::File, body: &str) -> R<()> {
    let mut zip = ZipWriter::new(file);
    archive_entry(&mut zip,"[Content_Types].xml",br#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#)?;
    archive_entry(&mut zip,"_rels/.rels",br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#)?;
    let mut xml = String::from(
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    );
    for line in body.lines() {
        let clean: String = line
            .chars()
            .filter(|c| !c.is_control() && !matches!(c, '\u{fffe}' | '\u{ffff}'))
            .collect();
        let line = clean
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        xml.push_str(&format!("<w:p><w:r><w:t>{line}</w:t></w:r></w:p>"));
    }
    xml.push_str("</w:body></w:document>");
    archive_entry(&mut zip, "word/document.xml", xml.as_bytes())?;
    zip.finish().map_err(err)?;
    Ok(())
}
fn pdf(file: &mut fs::File, body: &str) -> R<()> {
    use printpdf::{Mm, PdfDocument};
    let (doc, p, l) = PdfDocument::new("Transcript", Mm(210.), Mm(297.), "Captions");
    #[cfg(unix)]
    let font=doc.add_external_font(std::io::Cursor::new(include_bytes!("../desktop/RobotoMono.ttf").as_slice())).map_err(err)?;
    #[cfg(windows)]
    let font = doc
        .add_external_font(fs::File::open(r"C:\Windows\Fonts\consola.ttf").map_err(err)?)
        .map_err(err)?;
    let mut layer = doc.get_page(p).get_layer(l);
    let mut y = 275.;
    for line in body.lines() {
        let mut rest = line;
        loop {
            let n = rest.char_indices().nth(82).map_or(rest.len(), |(n, _)| {
                rest[..n].rfind(' ').filter(|i| *i > 0).unwrap_or(n)
            });
            if y < 20. {
                let (p, l) = doc.add_page(Mm(210.), Mm(297.), "Captions");
                layer = doc.get_page(p).get_layer(l);
                y = 275.;
            }
            layer.use_text(&rest[..n], 10., Mm(20.), Mm(y), &font);
            y -= 5.4;
            rest = rest[n..].trim_start();
            if rest.is_empty() {
                break;
            }
        }
    }
    file.write_all(&doc.save_to_bytes().map_err(err)?)
        .map_err(err)
}
fn parse(data: &str, timed: bool) -> R<String> {
    if data.trim_start().starts_with('{') {
        let j: Value = serde_json::from_str(data).map_err(err)?;
        let mut out = Vec::new();
        for event in j["events"].as_array().ok_or("Unknown caption format.")? {
            let text: String = event["segs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["utf8"].as_str())
                .collect();
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            if !text.is_empty() {
                out.push(if timed {
                    format!(
                        "[{}] {text}",
                        clock(event["tStartMs"].as_u64().unwrap_or(0))
                    )
                } else {
                    text
                })
            }
        }
        if out.is_empty() {
            return Err("Empty captions.".into());
        }
        return Ok(out.join("\r\n"));
    }
    let mut out = Vec::new();
    let mut stamp = None;
    let mut previous = String::new();
    for line in data.lines().map(str::trim) {
        if let Some((start, _)) = line.split_once(" --> ") {
            stamp = Some(start.replace(',', "."));
            continue;
        }
        if line.is_empty() {
            stamp = None;
            continue;
        }
        if let Some(start) = &stamp {
            let mut tag = false;
            let line: String = line
                .chars()
                .filter(|c| match c {
                    '<' => {
                        tag = true;
                        false
                    }
                    '>' => {
                        tag = false;
                        false
                    }
                    _ => !tag,
                })
                .collect();
            let line = line
                .trim()
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&")
                .replace("&quot;", "\"")
                .replace("&#39;", "'");
            if !line.is_empty() && line != previous {
                previous = line.clone();
                out.push(if timed {
                    format!("[{start}] {line}")
                } else {
                    line
                });
            }
        }
    }
    if out.is_empty() {
        return Err("No readable captions available.".into());
    }
    Ok(out.join("\r\n"))
}
fn fetch(link: &str) -> R<String> {
    let tools = Tools::find(false)?;
    if link.starts_with("https://www.youtube.com/") {
        return transcripts::prefer_ipv4(|ipv4| fetch_track(&tools, link, ipv4));
    }
    fetch_track(&tools, link, false)
}
fn fetch_track(tools: &Tools, link: &str, ipv4: bool) -> R<String> {
    let dir = tempfile::tempdir().map_err(err)?;
    let mut cmd = tools.youtube();
    if ipv4 {
        cmd.arg("--force-ipv4");
    }

    execute(
        cmd.current_dir(dir.path()).args([
            "--skip-download",
            "--write-subs",
            "--write-auto-subs",
            "--sub-format",
            "json3/vtt/srt",
            "--no-progress",
            "-o",
            "captions.%(ext)s",
            link,
        ]),
        |_| {},
    )?;
    for e in fs::read_dir(dir.path()).map_err(err)? {
        let path = e.map_err(err)?.path();
        if matches!(
            path.extension().and_then(|s| s.to_str()),
            Some("json3" | "vtt" | "srt")
        ) {
            return fs::read_to_string(path).map_err(err);
        }
    }
    Err("No supported captions found. Try another public video.".into())
}
pub fn transcript(v: &Value, base: &Path) -> R<Value> {
    let link = url(v["link"].as_str().unwrap_or(""))
        .ok_or("Paste a YouTube video, Short, TikTok video or YouTube channel.")?;
    let raw = match v["raw"].as_str().filter(|s| !s.is_empty()) {
        Some(s) => s.to_owned(),
        None => fetch(&link)?,
    };
    let body = parse(&raw, v["timed"] == true)?;
    let ext = v["ext"].as_str().unwrap_or("");
    let mut result = json!({"raw":raw,"body":body});
    if ext == "copy" || ext == "preview" {
        result["message"] = json!("Transcript ready.");
        return Ok(result);
    }
    fs::create_dir_all(base).map_err(err)?;
    let mut file = NamedTempFile::new_in(base).map_err(err)?;
    let text = format!("Transcript\r\n{link}\r\n\r\n{body}\r\n");
    match ext {
        "txt" => file.write_all(text.as_bytes()).map_err(err)?,
        "md" => write!(
            file,
            "# Transcript\r\n\r\n<{link}>\r\n\r\n{}\r\n",
            body.replace('<', "&lt;").replace("\r\n", "  \r\n")
        )
        .map_err(err)?,
        "docx" => word(file.as_file_mut(), &text)?,
        "pdf" => pdf(file.as_file_mut(), &text)?,
        _ => return Err("Choose an export format.".into()),
    }
    let id = link
        .trim_end_matches('/')
        .rsplit(['/', '='])
        .next()
        .unwrap_or("")
        .trim();
    let name = save(
        file,
        base,
        &format!("Transcript - {}", if id.is_empty() { "TikTok" } else { id }),
        ext,
    )?;
    result["message"] = json!(format!("Saved {name}"));
    Ok(result)
}

pub fn photo(s: &str) -> Option<String> {
    let (before, id) = s.trim().split_once("/photo/")?;
    let canonical = url(&format!("{before}/video/{id}"))?;
    canonical
        .starts_with("https://www.tiktok.com/@")
        .then(|| canonical.replace("/video/", "/photo/"))
}
fn get(url: &str, out: &Path) -> R<String> {
    let mut final_url = String::new();
    execute(
        command(Path::new(CURL))
            .args([
                "-q",
                "-fsSL",
                "--proto",
                "=https",
                "--max-redirs",
                "5",
                "--max-filesize",
                "25000000",
                "--max-time",
                "30",
                "-w",
                "%{url_effective}",
                "-o",
            ])
            .arg(out)
            .arg(url),
        |s| final_url = s.into(),
    )?;
    Ok(final_url)
}
fn images(html: &str) -> R<Vec<Vec<String>>> {
    let data = html
        .split_once("__UNIVERSAL_DATA_FOR_REHYDRATION__")
        .and_then(|(_, s)| s.split_once('>'))
        .and_then(|(_, s)| s.split_once("</script>"))
        .ok_or("TikTok did not return public post details.")?
        .0;
    let json: Value = serde_json::from_str(data).map_err(err)?;
    let list = json
        .pointer("/__DEFAULT_SCOPE__/webapp.video-detail/itemInfo/itemStruct/imagePost/images")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty() && a.len() <= 100)
        .ok_or("No public slideshow found. Check the TikTok photo link.")?;
    Ok(list
        .iter()
        .map(|i| {
            i["imageURL"]["urlList"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|s| {
                    let host = s
                        .strip_prefix("https://")
                        .and_then(|s| s.split_once('/'))
                        .map(|(h, _)| h)
                        .unwrap_or("");
                    host.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
                        && [
                            ".tiktokcdn.com",
                            ".tiktokcdn-eu.com",
                            ".tiktokcdn-us.com",
                            ".tiktok.com",
                            ".tiktokv.com",
                        ]
                        .iter()
                        .any(|d| host.ends_with(d))
                })
                .map(String::from)
                .collect()
        })
        .collect())
}
fn kind(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if data.get(4..12) == Some(b"ftypavif") {
        Some("avif")
    } else {
        None
    }
}
pub fn slides(input: &str, base: &Path) -> R<Value> {
    let tmp = tempfile::tempdir().map_err(err)?;
    let page = tmp.path().join("page");
    let normalize = |s: &str| photo(s).or_else(|| url(s).filter(|u| u.contains(".tiktok.com/")));
    let mut link = normalize(input).ok_or("Paste a TikTok slideshow link.")?;
    if !link.contains("/@") {
        let resolved = get(&link, &page)?;
        link = normalize(&resolved)
            .filter(|u| u.contains("/@"))
            .ok_or("Paste the full TikTok photo link.")?;
    }
    let id = link.rsplit('/').next().unwrap_or("");
    get(&link.replace("/photo/", "/video/"), &page)?;
    let list = images(&fs::read_to_string(page).map_err(err)?)?;
    fs::create_dir_all(base).map_err(err)?;
    let mut file = NamedTempFile::new_in(base).map_err(err)?;
    let mut zip = ZipWriter::new(file.as_file_mut());
    let part = tmp.path().join("image");
    for (n, urls) in list.iter().enumerate() {
        status(&format!("Saving image {} of {}…", n + 1, list.len()));
        let mut ok = false;
        for u in urls.iter().take(4) {
            if CANCEL.load(SeqCst) {
                return Err("Cancelled".into());
            }
            if get(u, &part).is_err() {
                continue;
            }
            let data = fs::read(&part).map_err(err)?;
            if let Some(ext) = kind(&data) {
                archive_entry(&mut zip, &format!("{:03}.{ext}", n + 1), &data)?;
                ok = true;
                break;
            }
        }
        if !ok {
            return Err(format!("Could not retrieve image {}. No ZIP saved.", n + 1));
        }
    }
    zip.finish().map_err(err)?;
    let name = save(file, base, &format!("TikTok - {id}"), "zip")?;
    Ok(json!({"message":format!("Saved {} images in {name}",list.len())}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Uses installed FFmpeg"]
    fn preview_frames() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let video = base.join("preview.mp4");
        let ff = Tools::locate(true, true).unwrap().ff;
        execute(
            command(&ff)
                .args([
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=320x180:rate=10:duration=2",
                    "-c:v",
                    "libx264",
                ])
                .arg(&video),
            |_| {},
        )
        .unwrap();
        let capture = |ms| {
            let (name, _, _) = render_frame(&mut command(&ff), video.as_os_str(), base, ms, 180)
                .unwrap_or_else(|e| panic!("{ms}: {e}"));
            let data = fs::read(base.join(&name)).unwrap();
            assert_eq!(&data[1..4], b"PNG");
            assert_eq!(&data[16..24], &[0, 0, 1, 64, 0, 0, 0, 180]);
            (name, data)
        };
        let (first, a) = capture(0);
        let (second, b) = capture(0);
        assert_ne!(first, second);
        assert_eq!(a, b);
        assert_eq!(capture(1050).1, capture(1099).1);
        assert_ne!(capture(1050).1, capture(1100).1);
        assert_ne!(a, capture(1999).1);
    }
    #[test]
    fn formats() {
        let dir = tempfile::tempdir().unwrap();
        for ext in ["txt", "md", "pdf", "docx", "copy"] {
            let v = json!({"link":"https://youtube.com/shorts/aqz-KE-bpKQ","raw":"WEBVTT\n\n00:00:01.000 --> 00:00:03.000\n<c>Fish &amp; chips</c>\n\n00:00:03.000 --> 00:00:04.000\nHello","timed":true,"ext":ext});
            let out = transcript(&v, dir.path()).unwrap();
            assert!(out["body"]
                .as_str()
                .unwrap()
                .starts_with("[00:00:01.000] Fish & chips"));
            if ext == "copy" {
                continue;
            }
            let path = dir.path().join(format!("Transcript - aqz-KE-bpKQ.{ext}"));
            let data = fs::read(path).unwrap();
            match ext {
                "pdf" => assert!(data.starts_with(b"%PDF-")),
                "docx" => {
                    let mut z = zip::ZipArchive::new(std::io::Cursor::new(data)).unwrap();
                    let mut xml = String::new();
                    z.by_name("word/document.xml")
                        .unwrap()
                        .read_to_string(&mut xml)
                        .unwrap();
                    assert!(xml.contains("Fish &amp; chips"));
                }
                _ => assert!(String::from_utf8(data).unwrap().contains("Fish & chips")),
            }
        }
    }
    #[test]
    fn formats_and_links() {
        assert_eq!(
            parse(
                r#"{"events":[{"tStartMs":1200,"segs":[{"utf8":"hello world"}]}]}"#,
                false
            )
            .unwrap(),
            "hello world"
        );
        assert_eq!(
            parse("1\n00:00:00,000 --> 00:00:05,000\nHello", false).unwrap(),
            "Hello"
        );
        assert!(photo("https://tiktok.com/@a/photo/123456789012?x=1").is_some());
        assert!(photo("https://nottiktok.com/@a/photo/123456789012").is_none());
        assert!(kind(b"<html>").is_none());
        assert!(images("<html>").is_err());
    }
    #[test]
    #[ignore = "Download captions from a public video to a temporary directory"]
    fn live_captions() {
        let dir = tempfile::tempdir().unwrap();
        let link = std::env::var("QD_CAPTIONS").unwrap_or_else(|_| {
            "https://www.tiktok.com/@hankgreen1/video/7047596209028074758".into()
        });
        let v = json!({"link":link,"ext":"txt","timed":true});
        let result = transcript(&v, dir.path()).unwrap();
        assert!(result["body"].as_str().unwrap().starts_with('['));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    #[test]
    #[ignore = "Uses a public YouTube Short and a Stanford lecture"]
    fn youtube_short_and_long() {
        let dir = tempfile::tempdir().unwrap();
        for (link, id, phrase, end, min) in [
            (
                "https://www.youtube.com/shorts/2i-S2N7cENw",
                "2i-S2N7cENw",
                "oxygen",
                "[1:00",
                25,
            ),
            (
                "https://www.youtube.com/watch?v=UF8uR6Z6KLc",
                "UF8uR6Z6KLc",
                "Stanford",
                "[15:01",
                200,
            ),
        ] {
            let out =
                transcript(&json!({"link":link,"ext":"txt","timed":true}), dir.path()).unwrap();
            let text =
                fs::read_to_string(dir.path().join(format!("Transcript - {id}.txt"))).unwrap();
            let body = out["body"].as_str().unwrap();
            assert!(
                text.contains(body)
                    && body.contains(phrase)
                    && body.contains(end)
                    && body.lines().count() >= min
            );
            println!("{id}: {} lines, {} bytes", body.lines().count(), text.len());
        }
    }
    #[test]
    #[ignore = "Live public slideshow"]
    fn live_slides() {
        let dir = tempfile::tempdir().unwrap();
        let result = slides(
            "https://www.tiktok.com/@thinkpad.x270.lover/photo/7594147928399219990",
            dir.path(),
        )
        .unwrap();
        println!("{result}");
        let mut z = zip::ZipArchive::new(
            fs::File::open(dir.path().join("TikTok - 7594147928399219990.zip")).unwrap(),
        )
        .unwrap();
        assert_eq!(z.len(), 3);
        for i in 0..3 {
            let mut data = vec![];
            let mut f = z.by_index(i).unwrap();
            assert!(f.name().starts_with(&format!("{:03}.", i + 1)));
            f.read_to_end(&mut data).unwrap();
            assert!(kind(&data).is_some());
        }
    }
}
