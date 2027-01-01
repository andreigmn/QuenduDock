use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use rodio::{buffer::SamplesBuffer, OutputStream, Sink};
use std::{
    io::Read,
    path::Path,
    process::{Child, Command, Stdio},
    sync::{
        mpsc::{sync_channel, Receiver, TryRecvError},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

const W: usize = 854;
const H: usize = 480;
const FPS: u64 = 25;
fn decoder(path: &Path, ms: u64, video: bool) -> std::io::Result<Child> {
    let mut c = Command::new("ffmpeg");
    c.stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .args([
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &format!("{:.3}", ms as f64 / 1000.),
            "-threads",
            "2",
            "-i",
        ])
        .arg(path);
    if video {
        c.args(["-an","-vf","fps=25,scale=854:480:force_original_aspect_ratio=decrease,pad=854:480:(ow-iw)/2:(oh-ih)/2,format=rgb24","-threads","1","-f","rawvideo","pipe:1"]);
    } else {
        c.args(["-vn", "-ac", "2", "-ar", "48000", "-f", "s16le", "pipe:1"]);
    }
    c.spawn()
}

struct Stream {
    video: Child,
    audio: Option<Child>,
    frames: Receiver<Vec<u8>>,
    output: Option<OutputStream>,
    sink: Option<Arc<Sink>>,
    started: Option<Instant>,
    base: u64,
    index: u64,
    single: bool,
}
impl Drop for Stream {
    fn drop(&mut self) {
        if let Some(s) = self.sink.take() {
            s.stop()
        }
        for p in std::iter::once(&mut self.video).chain(self.audio.iter_mut()) {
            let _ = p.kill();
            let _ = p.wait();
        }
    }
}

#[derive(Default)]
pub struct Player {
    stream: Option<Stream>,
    pub texture: Option<TextureHandle>,
    pub position: u64,
    pub volume: f32,
    pub full: bool,
    pub cached: bool,
    pub until: u64,
}
impl Player {
    pub fn running(&self) -> bool {
        self.stream.as_ref().is_some_and(|s| !s.single)
    }
    pub fn pause(&mut self) {
        self.stream = None
    }
    pub fn reset(&mut self) {
        self.pause();
        self.cached = false;
        self.position = 0;
        self.texture = None
    }
    pub fn start(&mut self, path: &Path, from: u64, end: u64, single: bool) -> Result<(), String> {
        self.pause();
        let mut video =
            decoder(path, from, true).map_err(|e| format!("Cannot start FFmpeg: {e}"))?;
        let mut reader = video.stdout.take().unwrap();
        let (tx, rx) = sync_channel(2);
        thread::spawn(move || loop {
            let mut data = vec![0; W * H * 3];
            if reader.read_exact(&mut data).is_err() || tx.send(data).is_err() {
                break;
            }
        });
        let mut stream = Stream {
            video,
            audio: None,
            frames: rx,
            output: None,
            sink: None,
            started: None,
            base: from,
            index: 0,
            single,
        };
        if !single {
            if let Ok((out, handle)) = OutputStream::try_default() {
                if let Ok(sink) = Sink::try_new(&handle) {
                    if let Ok(mut audio) = decoder(path, from, false) {
                        let mut reader = audio.stdout.take().unwrap();
                        let sink = Arc::new(sink);
                        sink.pause();
                        sink.set_volume(self.volume);
                        let weak = Arc::downgrade(&sink);
                        thread::spawn(move || {
                            let mut bytes = [0u8; 7680];
                            while reader.read_exact(&mut bytes).is_ok() {
                                loop {
                                    let Some(s) = weak.upgrade() else { return };
                                    if s.len() < 4 {
                                        let pcm: Vec<i16> = bytes
                                            .chunks_exact(2)
                                            .map(|p| i16::from_le_bytes([p[0], p[1]]))
                                            .collect();
                                        s.append(SamplesBuffer::new(2, 48000, pcm));
                                        break;
                                    }
                                    drop(s);
                                    thread::sleep(Duration::from_millis(8));
                                }
                            }
                        });
                        stream.output = Some(out);
                        stream.sink = Some(sink);
                        stream.audio = Some(audio);
                    }
                }
            }
        }
        self.position = from;
        self.until = end;
        self.stream = Some(stream);
        Ok(())
    }
    pub fn tick(&mut self, ctx: &Context) -> Result<(), String> {
        let Some(s) = self.stream.as_mut() else {
            return Ok(());
        };
        ctx.request_repaint_after(Duration::from_millis(16));
        let elapsed = s
            .started
            .map(|t| t.elapsed().as_millis() as u64)
            .unwrap_or_default();
        if s.base + elapsed >= self.until {
            self.pause();
            return Ok(());
        }
        if let Some(audio) = &s.sink {
            audio.set_volume(self.volume)
        }
        let mut last = None;
        while s.index * 1000 / FPS <= elapsed {
            match s.frames.try_recv() {
                Ok(bytes) => {
                    if s.index == 0 {
                        s.started = Some(Instant::now());
                        if let Some(audio) = &s.sink {
                            audio.play()
                        }
                    }
                    self.position = s.base + s.index * 1000 / FPS;
                    s.index += 1;
                    last = Some(bytes)
                }
                Err(TryRecvError::Disconnected) if last.is_none() => {
                    let failed = s.index == 0;
                    self.pause();
                    return if failed {
                        Err("FFmpeg could not decode the preview.".into())
                    } else {
                        Ok(())
                    };
                }
                _ => break,
            }
        }
        if let Some(data) = last {
            let frame = ColorImage::from_rgb([W, H], &data);
            match &mut self.texture {
                Some(t) => t.set(frame, TextureOptions::LINEAR),
                None => {
                    self.texture = Some(ctx.load_texture("preview", frame, TextureOptions::LINEAR))
                }
            }
            if s.single {
                self.pause()
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Uses a generated fixture"]
    fn native_preview() {
        let path = std::env::var_os("QD_VIDEO").unwrap();
        let ctx = Context::default();
        let mut p = Player::default();
        for ms in [0, 1300, 3200] {
            p.texture = None;
            p.start(Path::new(&path), ms, 4800, true).unwrap();
            let timeout = Instant::now() + Duration::from_secs(8);
            while p.texture.is_none() && Instant::now() < timeout {
                p.tick(&ctx).unwrap();
                thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(p.texture.as_ref().unwrap().size(), [W, H]);
            assert_eq!(p.position, ms);
        }
        p.start(Path::new(&path), 500, 930, false).unwrap();
        let limit = Instant::now() + Duration::from_secs(10);
        while p.running() && Instant::now() < limit {
            p.tick(&ctx).unwrap();
            thread::sleep(Duration::from_millis(12));
        }
        assert!(!p.running() && p.position > 500 && p.position < 930);
        let mut child = decoder(Path::new(&path), 0, false).unwrap();
        let mut buf = [0; 8192];
        child.stdout.take().unwrap().read_exact(&mut buf).unwrap();
        assert!(buf.iter().any(|&v| v != 0));
        let _ = child.kill();
        let _ = child.wait();
    }
}
