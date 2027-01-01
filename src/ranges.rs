// Older FFmpeg HTTP clients ask for open-ended byte ranges. Translate those
// reads into limited upstream requests during one frame capture. Never expose
// the signed URL or its headers to the local player.
use super::*;
use std::io::{self, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Duration;
pub struct Relay {
    pub url: String,
    stopped: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Drop for Relay {
    fn drop(&mut self) {
        self.stopped.store(true, SeqCst);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
pub fn serve(link: String, headers: Vec<String>) -> io::Result<Relay> {
    let socket = TcpListener::bind("127.0.0.1:0")?;
    socket.set_nonblocking(true)?;
    let mut random = [0u8; 24];
    fs::File::open("/dev/urandom")?.read_exact(&mut random)?;
    let path = format!(
        "/{}",
        random
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect::<String>()
    );
    let url = format!("http://{}{path}", socket.local_addr()?);
    let stopped = Arc::new(AtomicBool::new(false));
    let end = stopped.clone();
    let worker = thread::spawn(move || {
        while !end.load(SeqCst) && !CANCEL.load(SeqCst) {
            if let Ok((mut client, _)) = socket.accept() {
                let _ = respond(&mut client, &link, &headers, &path, &end);
            } else {
                thread::sleep(Duration::from_millis(8))
            }
        }
    });
    Ok(Relay {
        url,
        stopped,
        worker: Some(worker),
    })
}
fn respond(
    client: &mut TcpStream,
    link: &str,
    headers: &[String],
    path: &str,
    end: &AtomicBool,
) -> io::Result<()> {
    client.set_nonblocking(false)?;
    client.set_read_timeout(Some(Duration::from_secs(2)))?;
    client.set_write_timeout(Some(Duration::from_secs(2)))?;
    let mut req = BufReader::new((&*client).take(16384))
        .lines()
        .map_while(Result::ok)
        .take_while(|l| !l.is_empty());
    if !req
        .next()
        .unwrap_or_default()
        .starts_with(&format!("GET {path} HTTP/"))
    {
        return Ok(());
    }
    let mut pos = req
        .find_map(|l| {
            l.to_ascii_lowercase()
                .strip_prefix("range: bytes=")?
                .split_once('-')?
                .0
                .parse::<u64>()
                .ok()
        })
        .unwrap_or_default();
    let mut first = true;
    while !end.load(SeqCst) && !CANCEL.load(SeqCst) {
        let count = if first { 65536 } else { 524288 };
        let hi = pos.saturating_add(count - 1);
        let mut c = command(Path::new(CURL));
        c.args([
            "-q",
            "-fgsSL",
            "--proto",
            "=https,http",
            "--max-time",
            "12",
            "--max-filesize",
            &count.to_string(),
            "--range",
            &format!("{pos}-{hi}"),
            "-D",
            "-",
        ]);
        for h in headers {
            c.arg("-H").arg(h);
        }
        let reply = c.arg(link).output()?;
        if !reply.status.success() {
            break;
        }
        let mut data = reply.stdout.as_slice();
        let size = loop {
            let Some(split) = data.windows(4).position(|v| v == b"\r\n\r\n") else {
                return Ok(());
            };
            let head = String::from_utf8_lossy(&data[..split]).to_ascii_lowercase();
            data = &data[split + 4..];
            if head.lines().next().unwrap_or("").split_whitespace().nth(1) != Some("206") {
                if data.starts_with(b"HTTP/") {
                    continue;
                }
                return Ok(());
            }
            let Some((lo, total)) = head.lines().find_map(|l| {
                let (bounds, total) = l.strip_prefix("content-range: bytes ")?.split_once('/')?;
                Some((
                    bounds.split_once('-')?.0.parse::<u64>().ok()?,
                    total.parse::<u64>().ok()?,
                ))
            }) else {
                return Ok(());
            };
            if lo != pos
                || total <= lo
                || data.is_empty()
                || data.len() as u64 > count.min(total - lo)
            {
                return Ok(());
            }
            break total;
        };
        if first {
            write!(client,"HTTP/1.1 206 Partial Content\r\nAccept-Ranges: bytes\r\nContent-Range: bytes {pos}-{}/{size}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",size-1,size-pos)?;
            first = false;
        }
        client.write_all(data)?;
        pos += data.len() as u64;
        if pos >= size {
            break;
        }
        client.set_nonblocking(true)?;
        let closed = matches!(client.peek(&mut [0u8; 1]), Ok(0));
        client.set_nonblocking(false)?;
        if closed {
            break;
        }
    }
    Ok(())
}
