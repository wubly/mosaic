//! A one-shot loopback HTTP server for OAuth redirects.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{anyhow, Result};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const TIMEOUT: Duration = Duration::from_secs(5 * 60);

pub struct Callback {
    pub params: HashMap<String, String>,
    stream: TcpStream,
}

impl Callback {
    pub async fn respond(mut self, message: &str) {
        let body = format!(
            "<body style=\"font:16px system-ui;background:#141218;color:#e6e0e9;display:grid;place-items:center;height:100vh;margin:0\"><p>{message}</p></body>"
        );
        let reply = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = self.stream.write_all(reply.as_bytes()).await;
        let _ = self.stream.shutdown().await;
    }
}

pub async fn bind(port: u16) -> Result<TcpListener> {
    TcpListener::bind(("127.0.0.1", port)).await.map_err(|e| {
        if e.kind() == std::io::ErrorKind::AddrInUse {
            anyhow!("Port {port} is busy")
        } else {
            anyhow!(e)
        }
    })
}

/// Waits for a request to `path` and returns its query parameters.
pub async fn wait_for_callback(listener: &TcpListener, path: &str) -> Result<Callback> {
    let accept = async {
        loop {
            let (mut stream, _) = listener.accept().await?;
            let mut buf = vec![0u8; 8192];
            let n = stream.read(&mut buf).await?;
            let request = String::from_utf8_lossy(&buf[..n]).into_owned();
            let Some(target) = request.lines().next().and_then(|l| l.split(' ').nth(1)) else {
                continue;
            };
            let (p, query) = target.split_once('?').unwrap_or((target, ""));
            if p != path {
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
                continue;
            }
            return Ok::<_, anyhow::Error>(Callback {
                params: parse_query(query),
                stream,
            });
        }
    };
    tokio::time::timeout(TIMEOUT, accept)
        .await
        .map_err(|_| anyhow!("Sign-in timed out"))?
}

pub fn parse_query(query: &str) -> HashMap<String, String> {
    url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/oauth.rs"]
mod tests;
