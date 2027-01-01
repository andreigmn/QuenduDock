use super::*;

// Keep only the signed playback URL and request headers in memory.
pub(super) struct FrameSource {
    pub(super) url: String,
    pub(super) headers: Vec<String>,
    pub(super) hls: bool,
    resolved: std::time::Instant,
}

impl FrameSource {
    pub(super) fn resolve(cmd: &mut Command, resolution: u64) -> R<Self> {
        let fmt = format!("bv*[width>={resolution}][height>={resolution}]");
        let mut data = String::new();
        execute(
            cmd.args([
                "--skip-download",
                "--simulate",
                "--format-sort-force",
                "-S",
                "res,quality,fps,br",
                "-f",
                &fmt,
                "--print",
                "%(.{url,protocol,http_headers})j",
            ]),
            |s| data.push_str(s),
        )?;
        let meta: Value =
            serde_json::from_str(&data).map_err(|_| "Could not read the video stream.")?;
        let url = meta["url"]
            .as_str()
            .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
            .ok_or("No seekable high-resolution video stream.")?
            .to_owned();
        let hls = match meta["protocol"].as_str() {
            Some("http" | "https") => false,
            Some("m3u8" | "m3u8_native") => true,
            _ => return Err("This source does not support partial frame downloads.".into()),
        };
        let mut headers = Vec::new();
        if let Some(map) = meta["http_headers"].as_object() {
            for (name, value) in map {
                if matches!(
                    name.to_ascii_lowercase().as_str(),
                    "user-agent" | "referer" | "origin" | "accept" | "accept-language"
                ) {
                    if let Some(s) = value.as_str().filter(|s| !s.contains(['\r', '\n', '\0'])) {
                        headers.push(format!("{name}: {s}"));
                    }
                }
            }
        }
        Ok(Self {
            url,
            headers,
            hls,
            resolved: std::time::Instant::now(),
        })
    }

    pub(super) fn fresh(&self) -> bool {
        self.resolved.elapsed().as_secs() < 300
    }

    pub(super) fn configure(&self, ff: &mut Command) -> R<()> {
        ff.args([
            "-protocol_whitelist",
            "http,https,tls,tcp,crypto",
            "-rw_timeout",
            "15000000",
        ]);
        if !self.headers.is_empty() && (cfg!(windows) || self.hls) {
            ff.arg("-headers")
                .arg(format!("{}\r\n", self.headers.join("\r\n")));
        }
        // HLS uses time-indexed fragments. For ordinary URLs require a genuine
        // partial response before opening the stream, even at timestamp zero.
        if !self.hls {
            let mut probe = command(Path::new(CURL));
            probe.args([
                "-q",
                "-gsSL",
                "--proto",
                "=https,http",
                "--max-time",
                "15",
                "--range",
                "0-0",
                "--max-filesize",
                "1",
                "-o",
                if cfg!(windows){"NUL"}else{"/dev/null"},
                "-w",
                "%{http_code}",
            ]);
            for h in &self.headers {
                probe.arg("-H").arg(h);
            }
            let mut partial = false;
            let response = execute(probe.arg(&self.url), |s| partial = s.trim() == "206");
            if CANCEL.load(SeqCst) {
                return Err("Cancelled".into());
            }
            if response.is_err() || !partial {
                return Err("Could not verify partial access at full resolution. No full download was started.".into());
            }
            #[cfg(unix)]
            ff.args(["-seekable","1"]);
            #[cfg(windows)]
            ff.args([
                "-seekable",
                "1",
                "-initial_request_size",
                "65536",
                "-request_size",
                "524288",
            ]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    #[test]
    #[ignore = "Uses local FFmpeg and yt-dlp with a generated video on loopback"]
    fn partial_quality() {
        let tools = Tools::locate(true, true).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let video = base.join("test.mp4");
        execute(
            command(&tools.ff)
                .args([
                    "-loglevel",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=size=1920x1080:rate=10:duration=30",
                    "-vcodec",
                    "libx264",
                    "-preset",
                    "ultrafast",
                    "-g",
                    "20",
                    "-movflags",
                    "+faststart",
                ])
                .arg(&video),
            |_| {},
        )
        .unwrap();
        let bytes = fs::read(&video).unwrap();
        let size = bytes.len();
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let ranges = Arc::new(Mutex::new(Vec::new()));
        let log = ranges.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        server.set_nonblocking(true).unwrap();
        let handle = thread::spawn(move || {
            while !done.load(SeqCst) {
                let Ok((mut client, _)) = server.accept() else {
                    thread::sleep(std::time::Duration::from_millis(5));
                    continue;
                };
                client.set_nonblocking(false).unwrap();
                client
                    .set_read_timeout(Some(std::time::Duration::from_secs(3)))
                    .unwrap();
                let req = BufReader::new(&client)
                    .lines()
                    .map_while(Result::ok)
                    .take_while(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n")
                    .to_lowercase();
                if req.contains("get /refuse") {
                    let _ = write!(
                        client,
                        "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n"
                    );
                    continue;
                }
                let range = req
                    .lines()
                    .find_map(|s| s.strip_prefix("range: bytes="))
                    .unwrap_or("0-");
                let (lo, hi) = range.split_once('-').unwrap();
                let lo: usize = lo.parse().unwrap();
                let hi = hi.parse::<usize>().unwrap_or(size - 1).min(size - 1);
                if lo > hi {
                    let _ = write!(
                        client,
                        "HTTP/1.1 416 Range Not Satisfiable\r\nConnection: close\r\n\r\n"
                    );
                    continue;
                }
                log.lock().unwrap().push((lo, hi));
                let _=write!(client,"HTTP/1.1 206 Partial Content\r\nContent-Type: video/mp4\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {lo}-{hi}/{size}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",hi-lo+1);
                let _ = client.write_all(&bytes[lo..=hi]);
            }
        });
        let manifest = base.join("video.info.json");
        let info = json!({"id":"fixture","title":"Test","extractor":"generic","extractor_key":"Generic",
        "webpage_url":"https://example.invalid/test","formats":[
            {"url":format!("http://{addr}/low.mp4"),"width":640,"height":360,"format_id":"low","ext":"mp4","vcodec":"h264","acodec":"none"},
            {"url":format!("http://{addr}/test.mp4"),"width":1920,"height":1080,"format_id":"high","ext":"mp4","vcodec":"h264","acodec":"none"}
        ]});
        fs::write(&manifest, info.to_string()).unwrap();
        let mut source =
            FrameSource::resolve(tools.youtube().arg("--load-info-json").arg(&manifest), 1080)
                .unwrap();
        assert!(source.url.ends_with("/test.mp4"));
        for ms in [23456, 0, 29999] {
            ranges.lock().unwrap().clear();
            let (name, w, h) = exports::frame(&tools.ff, &source, base, ms, 1080).unwrap();
            assert_eq!((w, h), (1920, 1080));
            let (local, _, _) =
                exports::render_frame(&mut command(&tools.ff), video.as_os_str(), base, ms, 1080)
                    .unwrap();
            assert!(
                fs::read(base.join(name)).unwrap() == fs::read(base.join(local)).unwrap(),
                "wrong frame at {ms}"
            );
            let log = ranges.lock().unwrap();
            let n: usize = log.iter().map(|(a, b)| b - a + 1).sum();
            println!("{ms} ms: requested {n} of {size} bytes. {log:?}");
            assert!(n < size / 2);
        }
        source.url = format!("http://{addr}/refuse");
        assert!(source.configure(&mut command(&tools.ff)).is_err());
        stop.store(true, SeqCst);
        handle.join().unwrap();
    }
}
