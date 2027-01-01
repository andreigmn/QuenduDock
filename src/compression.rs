use super::*;
use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::UI::Controls::Dialogs::*;

thread_local! { static SOURCE: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; }

pub fn pick() {
    let mut buf = vec![0u16; 32768];
    let filter = wide("Video files\0*.mp4;*.mov;*.mkv;*.webm;*.avi;*.m4v;*.wmv;*.mts;*.m2ts\0");
    let mut dialog = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: WINDOW.load(SeqCst) as _,
        lpstrFilter: filter.as_ptr(),
        lpstrFile: buf.as_mut_ptr(),
        nMaxFile: buf.len() as u32,
        Flags: OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_EXPLORER,
        ..unsafe { std::mem::zeroed() }
    };
    if unsafe { GetOpenFileNameW(&mut dialog) } == 0 {
        return;
    }
    let n = buf.iter().position(|&x| x == 0).unwrap_or(buf.len());
    let path = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
    let bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or_default();
    notify(
        json!({"sourceFile":path.file_name().unwrap_or_default().to_string_lossy(),"bytes":bytes}),
    );
    SOURCE.set(Some(path))
}
pub fn selected() -> Option<PathBuf> {
    SOURCE.with_borrow(Clone::clone)
}

pub fn run(input: &Path, dir: &Path, mb: u64, mode: &str) -> R<String> {
    let (decoder, filters, encoder, lookahead) = match mode {
        "eco" => ("1", "1", "1", "4"),
        "performance" => ("3", "2", "6", "8"),
        _ => ("2", "1", "2", "6"),
    };
    if !(1..=2000).contains(&mb) {
        return Err("Choose a whole number from 1 to 2000 MB.".into());
    }
    let limit = mb * 1_000_000;
    let original = fs::metadata(input)
        .map_err(|_| "Choose the video again.")?
        .len();
    if original <= limit {
        return Ok(format!(
            "Already within {mb} MB. Original kept without re-encoding."
        ));
    }
    let ff = Tools::locate(true, true)?.ff;
    let mut raw = String::new();
    execute(
        command(&ff.with_file_name("ffprobe.exe"))
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-show_entries",
                "format=duration:stream=codec_type",
                "-of",
                "json",
                "-i",
            ])
            .arg(input),
        |s| raw.push_str(s),
    )?;
    let meta: Value = serde_json::from_str(&raw).map_err(|_| "Can't read this video.")?;
    let seconds = meta["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d > 0.)
        .ok_or("Unknown video duration.")?;
    let audio = meta["streams"]
        .as_array()
        .is_some_and(|s| s.iter().any(|a| a["codec_type"] == "audio"));
    let total = (limit as f64 * 7.6 / seconds / 1000.) as u64;
    let sound = if audio { (total / 6).clamp(48, 128) } else { 0 };
    let mut rate = total.saturating_sub(sound).min(50000);
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(
        ".qd-compress-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::create_dir(&tmp).map_err(|e| e.to_string())?;
    let result = (|| {
        for attempt in 0..3 {
            if rate < 70 {
                return Err(
                    "This video needs a larger target. Increase the size or shorten the video."
                        .into(),
                );
            }
            let edge = match rate {
                0..=280 => 480,
                281..=650 => 720,
                651..=1400 => 960,
                1401..=3000 => 1280,
                3001..=8000 => 1920,
                _ => 3840,
            };
            {
                notify(json!({"encoding":true,"seconds":seconds,"retry":attempt}));
                let mut c = command(&ff);
                if mode == "eco" {
                    c.creation_flags(
                        0x08000000
                            | windows_sys::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS,
                    );
                }
                c.current_dir(&tmp).args(["-nostdin","-y","-v","error","-progress","pipe:1","-threads",decoder,"-filter_threads",filters,"-protocol_whitelist","file","-i"]).arg(input)
 .args(["-map","0:V:0","-map_metadata","-1","-map_chapters","-1","-vf",&format!("scale=w=min({edge}\\,iw):h=min({edge}\\,ih):force_original_aspect_ratio=decrease:force_divisible_by=2,format=yuv420p"),"-c:v","libx264","-preset","veryfast","-threads",encoder,"-rc-lookahead",lookahead,"-b:v",&format!("{rate}k")]);
                if audio {
                    c.args([
                        "-map",
                        "0:a:0",
                        "-ac",
                        "2",
                        "-c:a",
                        "aac",
                        "-b:a",
                        &format!("{sound}k"),
                    ]);
                }
                c.args(["-movflags", "+faststart", "compressed.mp4"]);
                execute(&mut c, |_| {})?;
            }
            let file = tmp.join("compressed.mp4");
            let bytes = fs::metadata(&file).map_err(|e| e.to_string())?.len();
            if bytes > limit {
                rate = rate * limit / bytes * 90 / 100;
                continue;
            }
            if bytes == 0 || CANCEL.load(SeqCst) {
                return Err("Cancelled".into());
            }
            let stem: String = input
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .chars()
                .take(80)
                .collect();
            for i in 0..10000 {
                let suffix = if i == 0 {
                    String::new()
                } else {
                    format!(" ({i})")
                };
                let name = format!("{stem} - compressed{suffix}.mp4");
                let dest = dir.join(&name);
                if unsafe {
                    MoveFileWLocal(
                        wide(&file.to_string_lossy()).as_ptr(),
                        wide(&dest.to_string_lossy()).as_ptr(),
                    )
                } != 0
                {
                    #[cfg(not(test))]
                    remember(dir, &format!("Saved  •  {name}"));
                    return Ok(format!("Saved {name} · {:.2} MB", bytes as f64 / 1e6));
                }
                if !dest.exists() {
                    return Err(std::io::Error::last_os_error().to_string());
                }
            }
            return Err("Choose another folder.".into());
        }
        Err("Could not meet this limit. Try a larger target.".into())
    })();
    let _ = fs::remove_dir_all(tmp);
    result
}
#[test]
#[ignore = "Set QD_VIDEO to a video larger than 19 MB and QD_DEST to a test folder"]
fn compression_limit() {
    let path = PathBuf::from(std::env::var_os("QD_VIDEO").unwrap());
    let dest = PathBuf::from(std::env::var_os("QD_DEST").unwrap());
    assert!(run(&path, &dest, 0, "balanced").is_err());
    for mode in ["eco", "balanced", "performance"] {
        let out = dest.join(mode);
        let msg = run(&path, &out, 19, mode).unwrap();
        println!("{mode}: {msg}");
        assert!(msg.starts_with("Saved"));
        let bytes = fs::metadata(out.join("fixture - compressed.mp4"))
            .unwrap()
            .len();
        assert!(bytes > 0 && bytes <= 19_000_000);
    }
}
