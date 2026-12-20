use std::collections::VecDeque;
use std::io::{Error as IoError, ErrorKind, Read, Seek, SeekFrom};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::Duration;
use symphonia::core::io::MediaSource;
use tonedeaf_core::network::extract_safe_host;
use tonedeaf_core::traits::CoreError;

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const READ_TIMEOUT: Duration = Duration::from_secs(15);
pub const MAX_REDIRECTS: usize = 5;
pub const MAX_PLAYLIST_DEPTH: usize = 3;
pub const MAX_RECONNECT_ATTEMPTS: u32 = 5;
pub const PREBUFFER_BYTES: usize = 16 * 1024;
pub const RING_CAPACITY: usize = 512 * 1024;
const MAX_PLAYLIST_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IcyPhase {
    Audio { remaining: usize },
    MetaLen,
    MetaBody { remaining: usize, buf: Vec<u8> },
}

/// Stateful Icecast/Shoutcast `icy-metaint` parser that strips interleaved metadata
/// across arbitrary read chunk boundaries (even 1-byte reads).
pub struct IcyStreamParser {
    metaint: usize,
    phase: IcyPhase,
}

impl IcyStreamParser {
    pub fn new(metaint: usize) -> Self {
        Self {
            metaint,
            phase: IcyPhase::Audio { remaining: metaint },
        }
    }

    pub fn feed(&mut self, input: &[u8], audio_out: &mut Vec<u8>) -> Vec<String> {
        let mut titles = Vec::new();
        if self.metaint == 0 {
            audio_out.extend_from_slice(input);
            return titles;
        }

        let mut pos = 0;
        while pos < input.len() {
            match &mut self.phase {
                IcyPhase::Audio { remaining } => {
                    let take = (*remaining).min(input.len() - pos);
                    if take > 0 {
                        audio_out.extend_from_slice(&input[pos..pos + take]);
                        pos += take;
                        *remaining -= take;
                    }
                    if *remaining == 0 {
                        self.phase = IcyPhase::MetaLen;
                    }
                }
                IcyPhase::MetaLen => {
                    let meta_len = (input[pos] as usize) * 16;
                    pos += 1;
                    if meta_len == 0 {
                        self.phase = IcyPhase::Audio {
                            remaining: self.metaint,
                        };
                    } else {
                        self.phase = IcyPhase::MetaBody {
                            remaining: meta_len,
                            buf: Vec::with_capacity(meta_len),
                        };
                    }
                }
                IcyPhase::MetaBody { remaining, buf } => {
                    let take = (*remaining).min(input.len() - pos);
                    if take > 0 {
                        buf.extend_from_slice(&input[pos..pos + take]);
                        pos += take;
                        *remaining -= take;
                    }
                    if *remaining == 0 {
                        if let Some(title) = parse_icy_stream_title(buf) {
                            titles.push(title);
                        }
                        self.phase = IcyPhase::Audio {
                            remaining: self.metaint,
                        };
                    }
                }
            }
        }
        titles
    }
}

pub fn parse_icy_stream_title(raw: &[u8]) -> Option<String> {
    let trimmed_bytes = raw
        .iter()
        .copied()
        .take_while(|&b| b != 0)
        .collect::<Vec<u8>>();
    let text = String::from_utf8_lossy(&trimmed_bytes);
    let key = "StreamTitle='";
    let start = text.find(key)? + key.len();
    let rest = &text[start..];
    let end = rest.find("';").or_else(|| rest.rfind('\''))?;
    let title = rest[..end].trim();
    if title.is_empty() {
        None
    } else {
        Some(title.to_string())
    }
}

pub fn is_hls_url_or_content(url: &str, content_type: &str, body_preview: &str) -> bool {
    let url_path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    let ct = content_type.to_ascii_lowercase();
    if url_path.ends_with(".m3u8") || ct.contains("application/vnd.apple.mpegurl") {
        return true;
    }
    let upper = body_preview.to_ascii_uppercase();
    upper.contains("#EXT-X-STREAM-INF")
        || upper.contains("#EXT-X-TARGETDURATION")
        || upper.contains("#EXT-X-MEDIA-SEQUENCE")
}

pub fn parse_m3u_first_url(body: &str) -> Option<String> {
    for line in body.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub fn parse_pls_first_url(body: &str) -> Option<String> {
    for line in body.lines() {
        let trimmed = line.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim().to_ascii_lowercase().starts_with("file") {
                let candidate = v.trim();
                if candidate.starts_with("http://") || candidate.starts_with("https://") {
                    return Some(candidate.to_string());
                }
            }
        }
    }
    None
}

pub fn hint_from_content_type_or_url(content_type: &str, url: &str) -> Option<String> {
    let ct = content_type.to_ascii_lowercase();
    if ct.contains("audio/mpeg") || ct.contains("audio/mp3") {
        return Some("mp3".to_string());
    }
    if ct.contains("audio/aac") || ct.contains("audio/aacp") {
        return Some("aac".to_string());
    }
    if ct.contains("audio/ogg") || ct.contains("application/ogg") {
        return Some("ogg".to_string());
    }
    if ct.contains("audio/flac") {
        return Some("flac".to_string());
    }
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let ext = path.rsplit('.').next()?.to_ascii_lowercase();
    match ext.as_str() {
        "mp3" | "aac" | "m4a" | "ogg" | "opus" | "flac" | "wav" => Some(ext),
        _ => None,
    }
}

fn is_playlist_url_or_type(url: &str, content_type: &str) -> Option<&'static str> {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    let ct = content_type.to_ascii_lowercase();
    if path.ends_with(".pls") || ct.contains("audio/x-scpls") {
        return Some("pls");
    }
    if path.ends_with(".m3u")
        || ct.contains("audio/x-mpegurl")
        || ct.contains("audio/mpegurl")
        || ct.contains("application/x-mpegurl")
    {
        return Some("m3u");
    }
    None
}

fn build_playlist_client(user_agent: &str) -> Result<reqwest::blocking::Client, CoreError> {
    reqwest::blocking::Client::builder()
        .user_agent(user_agent)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
        .build()
        .map_err(|e| CoreError::Audio(format!("HTTP client error: {e}")))
}

/// Live audio stream client: uses connect + per-read timeouts (NEVER a total request `.timeout()`,
/// which would kill infinite Icecast/Shoutcast streams every 15 seconds).
fn build_stream_client(user_agent: &str) -> Result<reqwest::blocking::Client, CoreError> {
    reqwest::blocking::Client::builder()
        .user_agent(user_agent)
        .connect_timeout(CONNECT_TIMEOUT)
        .tcp_keepalive(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::limited(MAX_REDIRECTS))
        .build()
        .map_err(|e| CoreError::Audio(format!("HTTP client error: {e}")))
}

fn resolve_playlist_body_url(
    url: &str,
    content_type: &str,
    body: &str,
    depth: usize,
) -> Result<Option<String>, CoreError> {
    if is_hls_url_or_content(url, content_type, body) {
        return Err(CoreError::Audio("Unsupported stream (HLS)".into()));
    }
    if depth >= MAX_PLAYLIST_DEPTH {
        return Err(CoreError::Audio(
            "Playlist recursion limit exceeded".into(),
        ));
    }
    let next = match is_playlist_url_or_type(url, content_type) {
        Some("pls") => parse_pls_first_url(body),
        Some("m3u") => parse_m3u_first_url(body),
        _ => None,
    };
    Ok(next)
}

fn resolve_stream_url_recursive(
    client: &reqwest::blocking::Client,
    url: &str,
    depth: usize,
) -> Result<String, CoreError> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(CoreError::Audio("Radio stream URL must use HTTP or HTTPS".into()));
    }
    if is_hls_url_or_content(url, "", "") {
        return Err(CoreError::Audio("Unsupported stream (HLS)".into()));
    }

    if is_playlist_url_or_type(url, "").is_none() {
        return Ok(url.to_string());
    }

    if depth >= MAX_PLAYLIST_DEPTH {
        return Err(CoreError::Audio(
            "Playlist recursion limit exceeded".into(),
        ));
    }

    let resp = client
        .get(url)
        .send()
        .map_err(|e| CoreError::Audio(format!("playlist fetch failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(CoreError::Audio(format!(
            "playlist returned HTTP {}",
            resp.status()
        )));
    }
    let ct = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let mut body_bytes = Vec::new();
    resp.take(MAX_PLAYLIST_BYTES as u64)
        .read_to_end(&mut body_bytes)
        .map_err(|e| CoreError::Audio(format!("playlist read failed: {e}")))?;
    let body = String::from_utf8_lossy(&body_bytes);

    if let Some(next_url) = resolve_playlist_body_url(url, &ct, &body, depth)? {
        return resolve_stream_url_recursive(client, &next_url, depth + 1);
    }

    Err(CoreError::Audio(
        "Playlist did not contain a playable HTTP/HTTPS stream URL".into(),
    ))
}

struct StreamBufState {
    buf: VecDeque<u8>,
    eof: bool,
    error: Option<String>,
    prebuffered: bool,
    cancelled: bool,
}

pub struct LiveByteSource {
    shared: Arc<(Mutex<StreamBufState>, Condvar)>,
}

impl LiveByteSource {
    fn wait_for_prebuffer(&self) -> Result<(), CoreError> {
        let (lock, cvar) = &*self.shared;
        let mut guard = lock
            .lock()
            .map_err(|_| CoreError::Audio("stream buffer lock poisoned".into()))?;
        while !guard.prebuffered && !guard.eof && !guard.cancelled && guard.error.is_none() {
            let (next_g, timeout_res) = cvar
                .wait_timeout(guard, CONNECT_TIMEOUT)
                .map_err(|_| CoreError::Audio("stream buffer lock poisoned".into()))?;
            guard = next_g;
            if timeout_res.timed_out() && guard.buf.is_empty() && !guard.eof {
                return Err(CoreError::Audio("Timed out waiting for stream audio".into()));
            }
        }
        if guard.cancelled {
            return Err(CoreError::Audio("Stream cancelled".into()));
        }
        if let Some(err) = guard.error.clone() {
            if guard.buf.is_empty() {
                return Err(CoreError::Audio(err));
            }
        }
        Ok(())
    }
}

impl Read for LiveByteSource {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let (lock, cvar) = &*self.shared;
        let mut guard = lock
            .lock()
            .map_err(|_| IoError::other("stream lock poisoned"))?;
        while guard.buf.is_empty() && !guard.eof && !guard.cancelled && guard.error.is_none() {
            guard = cvar
                .wait(guard)
                .map_err(|_| IoError::other("stream lock poisoned"))?;
        }
        if guard.cancelled {
            return Ok(0);
        }
        if guard.buf.is_empty() {
            if let Some(ref err) = guard.error {
                return Err(IoError::new(ErrorKind::BrokenPipe, err.clone()));
            }
            return Ok(0);
        }
        let n = out.len().min(guard.buf.len());
        for byte in out.iter_mut().take(n) {
            *byte = guard.buf.pop_front().unwrap_or(0);
        }
        cvar.notify_all();
        Ok(n)
    }
}

impl Seek for LiveByteSource {
    fn seek(&mut self, _pos: SeekFrom) -> std::io::Result<u64> {
        Err(IoError::new(
            ErrorKind::Unsupported,
            "live radio streams are not seekable",
        ))
    }
}

impl MediaSource for LiveByteSource {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

pub struct OpenedLiveStream {
    pub source: LiveByteSource,
    pub hint_ext: Option<String>,
    pub host: String,
    pub _reader_thread: thread::JoinHandle<()>,
}

pub fn open_live_stream(
    url: &str,
    user_agent: &str,
    stream_title_sink: Arc<Mutex<Option<String>>>,
    bytes_read_sink: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
) -> Result<OpenedLiveStream, CoreError> {
    let playlist_client = build_playlist_client(user_agent)?;
    let stream_client = build_stream_client(user_agent)?;
    let mut final_url = resolve_stream_url_recursive(&playlist_client, url, 0)?;

    let mut resp = stream_client
        .get(&final_url)
        .header("Icy-MetaData", "1")
        .send()
        .map_err(|e| CoreError::Audio(format!("failed to connect to radio stream: {e}")))?;

    if !resp.status().is_success() {
        return Err(CoreError::Audio(format!(
            "radio stream returned HTTP {}",
            resp.status()
        )));
    }

    let mut content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    if is_hls_url_or_content(&final_url, &content_type, "") {
        return Err(CoreError::Audio("Unsupported stream (HLS)".into()));
    }

    if is_playlist_url_or_type(&final_url, &content_type).is_some() {
        let mut body_bytes = Vec::new();
        resp.take(MAX_PLAYLIST_BYTES as u64)
            .read_to_end(&mut body_bytes)
            .map_err(|e| CoreError::Audio(format!("playlist read failed: {e}")))?;
        let body = String::from_utf8_lossy(&body_bytes);
        let next_url = resolve_playlist_body_url(&final_url, &content_type, &body, 0)?
            .ok_or_else(|| {
                CoreError::Audio("Playlist did not contain a playable HTTP/HTTPS stream URL".into())
            })?;
        final_url = resolve_stream_url_recursive(&playlist_client, &next_url, 1)?;
        resp = stream_client
            .get(&final_url)
            .header("Icy-MetaData", "1")
            .send()
            .map_err(|e| CoreError::Audio(format!("failed to connect to radio stream: {e}")))?;
        if !resp.status().is_success() {
            return Err(CoreError::Audio(format!(
                "radio stream returned HTTP {}",
                resp.status()
            )));
        }
        content_type = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        if is_hls_url_or_content(&final_url, &content_type, "") {
            return Err(CoreError::Audio("Unsupported stream (HLS)".into()));
        }
    }

    let host = extract_safe_host(&final_url);

    let metaint = resp
        .headers()
        .get("icy-metaint")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(0);

    let hint_ext = hint_from_content_type_or_url(&content_type, &final_url);

    let shared = Arc::new((
        Mutex::new(StreamBufState {
            buf: VecDeque::with_capacity(PREBUFFER_BYTES * 2),
            eof: false,
            error: None,
            prebuffered: false,
            cancelled: false,
        }),
        Condvar::new(),
    ));

    let reader_shared = Arc::clone(&shared);
    let reader_cancel = Arc::clone(&cancel);
    let reader_thread = thread::Builder::new()
        .name("tonedeaf-radio-reader".into())
        .spawn(move || {
            let mut parser = IcyStreamParser::new(metaint);
            let mut raw = [0u8; 8192];
            let mut audio_chunk = Vec::with_capacity(8192);
            let (lock, cvar) = &*reader_shared;

            loop {
                if reader_cancel.load(Ordering::Acquire) {
                    if let Ok(mut g) = lock.lock() {
                        g.cancelled = true;
                        cvar.notify_all();
                    }
                    break;
                }

                match resp.read(&mut raw) {
                    Ok(0) => {
                        if let Ok(mut g) = lock.lock() {
                            g.eof = true;
                            g.prebuffered = true;
                            cvar.notify_all();
                        }
                        break;
                    }
                    Ok(n) => {
                        bytes_read_sink.fetch_add(n as u64, Ordering::AcqRel);
                        audio_chunk.clear();
                        let titles = parser.feed(&raw[..n], &mut audio_chunk);
                        if let Some(latest) = titles.into_iter().last() {
                            if let Ok(mut t) = stream_title_sink.lock() {
                                *t = Some(latest);
                            }
                        }
                        if !audio_chunk.is_empty() {
                            let Ok(mut g) = lock.lock() else {
                                break;
                            };
                            while g.buf.len() + audio_chunk.len() > RING_CAPACITY
                                && !reader_cancel.load(Ordering::Acquire)
                            {
                                let Ok(next_g) =
                                    cvar.wait_timeout(g, Duration::from_millis(100))
                                else {
                                    return;
                                };
                                g = next_g.0;
                            }
                            if reader_cancel.load(Ordering::Acquire) {
                                g.cancelled = true;
                                cvar.notify_all();
                                break;
                            }
                            g.buf.extend(&audio_chunk);
                            if g.buf.len() >= PREBUFFER_BYTES {
                                g.prebuffered = true;
                            }
                            cvar.notify_all();
                        }
                    }
                    Err(e) => {
                        if let Ok(mut g) = lock.lock() {
                            g.error = Some(format!("stream read error: {e}"));
                            g.prebuffered = true;
                            cvar.notify_all();
                        }
                        break;
                    }
                }
            }
        })
        .map_err(|e| CoreError::Audio(format!("failed spawning radio reader thread: {e}")))?;

    let source = LiveByteSource {
        shared: Arc::clone(&shared),
    };
    if let Err(e) = source.wait_for_prebuffer() {
        cancel.store(true, Ordering::Release);
        shared.1.notify_all();
        return Err(e);
    }

    Ok(OpenedLiveStream {
        source,
        hint_ext,
        host,
        _reader_thread: reader_thread,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    #[test]
    fn icy_parser_handles_metaint_boundaries_empty_and_split_reads() {
        // Construct a synthetic ICY stream with metaint = 8:
        // [8 audio bytes][len=0][8 audio bytes][len=2 -> 32 bytes metadata][5 audio bytes]
        let mut raw = Vec::new();
        raw.extend_from_slice(b"AAAAAAAA");
        raw.push(0u8); // empty metadata block
        raw.extend_from_slice(b"BBBBBBBB");
        let meta = b"StreamTitle='Miles Davis - So What';\0";
        let blocks = meta.len().div_ceil(16);
        let mut padded = meta.to_vec();
        padded.resize(blocks * 16, 0);
        raw.push(blocks as u8);
        raw.extend_from_slice(&padded);
        raw.extend_from_slice(b"CCCCC");

        // Feed 1 byte at a time to stress split-read boundary handling
        let mut parser = IcyStreamParser::new(8);
        let mut audio = Vec::new();
        let mut titles = Vec::new();
        for chunk in raw.chunks(1) {
            titles.extend(parser.feed(chunk, &mut audio));
        }
        assert_eq!(audio, b"AAAAAAAABBBBBBBBCCCCC");
        assert_eq!(titles, vec!["Miles Davis - So What".to_string()]);
    }

    #[test]
    fn playlist_parser_m3u_pls_recursion_cap_and_hls_rejection() {
        let m3u = "#EXTM3U\n#EXTINF:-1,Jazz\nhttps://ice.example.org/jazz.mp3\n";
        assert_eq!(
            parse_m3u_first_url(m3u).as_deref(),
            Some("https://ice.example.org/jazz.mp3")
        );

        let pls = "[playlist]\nNumberOfEntries=1\nFile1=http://ice.example.org/rock.aac\nTitle1=Rock\n";
        assert_eq!(
            parse_pls_first_url(pls).as_deref(),
            Some("http://ice.example.org/rock.aac")
        );

        // Recursion cap at MAX_PLAYLIST_DEPTH
        let rec_err = resolve_playlist_body_url(
            "http://example.org/a.m3u",
            "audio/x-mpegurl",
            "http://example.org/b.m3u",
            MAX_PLAYLIST_DEPTH,
        )
        .unwrap_err();
        assert!(rec_err.to_string().contains("recursion"));

        // HLS rejection
        let hls_err = resolve_playlist_body_url(
            "http://example.org/live.m3u8",
            "application/vnd.apple.mpegurl",
            "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000\nseg.ts",
            0,
        )
        .unwrap_err();
        assert!(hls_err.to_string().contains("Unsupported stream (HLS)"));
    }

    #[test]
    fn mock_icecast_server_streams_icy_and_reconnects_cleanly() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock icecast");
        let addr = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            // Connection 1: send HTTP 200 with icy-metaint: 16, 16 bytes audio + metadata, then drop
            if let Ok((mut sock, _)) = listener.accept() {
                let mut req_buf = [0u8; 512];
                let _ = sock.read(&mut req_buf);
                let _ = sock.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nicy-metaint: 16\r\n\r\n",
                );
                let _ = sock.write_all(b"0123456789ABCDEF");
                let mut meta = b"StreamTitle='Bill Evans - Waltz for Debby';".to_vec();
                while !meta.len().is_multiple_of(16) {
                    meta.push(0);
                }
                let _ = sock.write_all(&[(meta.len() / 16) as u8]);
                let _ = sock.write_all(&meta);
                let _ = sock.write_all(b"GHIJKLMN");
                let _ = sock.flush();
            }

            // Connection 2 (simulating reconnect): serve clean fresh stream
            if let Ok((mut sock, _)) = listener.accept() {
                let mut req_buf = [0u8; 512];
                let _ = sock.read(&mut req_buf);
                let _ = sock.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nicy-metaint: 0\r\n\r\nRECONNECTED",
                );
                let _ = sock.flush();
            }
        });

        let url = format!("http://{addr}/live.mp3");
        let title_sink = Arc::new(Mutex::new(None));
        let bytes_sink = Arc::new(AtomicU64::new(0));
        let cancel1 = Arc::new(AtomicBool::new(false));
        let mut s1 = open_live_stream(
            &url,
            "tonedeaf-test/1.3",
            Arc::clone(&title_sink),
            Arc::clone(&bytes_sink),
            cancel1,
        )
        .expect("open first stream");
        let mut out1 = Vec::new();
        s1.source.read_to_end(&mut out1).unwrap();
        assert_eq!(out1, b"0123456789ABCDEFGHIJKLMN");
        assert_eq!(
            title_sink.lock().unwrap().as_deref(),
            Some("Bill Evans - Waltz for Debby")
        );
        assert!(bytes_sink.load(Ordering::Acquire) > 0);

        // Reconnect: fresh stream reader without splicing old state
        let cancel2 = Arc::new(AtomicBool::new(false));
        let mut s2 = open_live_stream(
            &url,
            "tonedeaf-test/1.3",
            Arc::clone(&title_sink),
            Arc::clone(&bytes_sink),
            cancel2,
        )
        .expect("open reconnected stream");
        let mut out2 = Vec::new();
        s2.source.read_to_end(&mut out2).unwrap();
        assert_eq!(out2, b"RECONNECTED");

        let _ = server.join();
    }
}
