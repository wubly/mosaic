use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

/// Serves `body` with Range support, cutting each of the first `cuts` responses short.
fn flaky_server(body: Vec<u8>, cuts: usize) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for (served, conn) in listener.incoming().enumerate() {
            let Ok(mut conn) = conn else { return };
            let mut from = 0usize;
            let mut reader = BufReader::new(conn.try_clone().unwrap());
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("range: bytes=") {
                    from = v.trim().trim_end_matches('-').parse().unwrap_or(0);
                }
            }
            let rest = &body[from..];
            let _ = write!(
                conn,
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\n\
                 Content-Range: bytes {}-{}/{}\r\nConnection: close\r\n\r\n",
                rest.len(),
                from,
                body.len() - 1,
                body.len()
            );
            let send = if served < cuts {
                rest.len().min(100_000)
            } else {
                rest.len()
            };
            let _ = conn.write_all(&rest[..send]);
        }
    });
    format!("http://{addr}/track")
}

#[test]
fn dropped_connections_resume_where_they_stopped() {
    let body: Vec<u8> = (0..1_000_000u32).map(|i| (i % 251) as u8).collect();
    let url = flaky_server(body.clone(), 3);
    let ctx = SourceCtx {
        duration_hint: None,
        out_rate: 48_000,
        buffering: Arc::new(|_| {}),
        cancel: Arc::new(AtomicBool::new(false)),
    };
    let (mut source, _) = HttpSource::open(&url, &ctx).unwrap();
    let mut got = Vec::new();
    source.read_to_end(&mut got).unwrap();
    assert_eq!(got.len(), body.len());
    assert!(got == body);
}
