use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

fn wiring(count: Arc<AtomicUsize>) -> Arc<Wiring> {
    Arc::new(Wiring {
        on_message: Box::new(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
        }),
        on_disconnect: Box::new(|| {}),
        outbox: Mutex::new(None),
    })
}

async fn connect(
    port: u16,
    origin: &str,
) -> Result<tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>> {
    let mut req = format!("ws://127.0.0.1:{port}/ws").into_client_request()?;
    req.headers_mut().insert("origin", origin.parse()?);
    Ok(tokio_tungstenite::connect_async(req).await?.0)
}

#[tokio::test]
async fn serves_the_page_and_refuses_other_paths() {
    let (_tx, rx) = tokio::sync::oneshot::channel();
    let bridge = start("s".into(), wiring(Arc::default()), rx).await.unwrap();
    let get = |path: &'static str| async move {
        let mut s = TcpStream::connect(("127.0.0.1", bridge.port))
            .await
            .unwrap();
        s.write_all(format!("GET {path} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
            .await
            .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    };
    let page = get("/player").await;
    assert!(page.starts_with("HTTP/1.1 200") && page.contains("Spotify.Player"));
    assert!(get("/token").await.starts_with("HTTP/1.1 404"));
}

#[tokio::test]
async fn the_socket_needs_our_origin_and_the_secret() {
    let count = Arc::new(AtomicUsize::new(0));
    let (_tx, rx) = tokio::sync::oneshot::channel();
    let bridge = start("right".into(), wiring(Arc::clone(&count)), rx)
        .await
        .unwrap();
    let origin = format!("http://127.0.0.1:{}", bridge.port);

    assert!(
        connect(bridge.port, "https://evil.example").await.is_err(),
        "foreign origin"
    );

    let mut wrong = connect(bridge.port, &origin).await.unwrap();
    wrong
        .send(WsMessage::text(
            r#"{"type":"hello","secret":"wrong","v":1}"#,
        ))
        .await
        .unwrap();
    wrong
        .send(WsMessage::text(r#"{"type":"ready","device_id":"x"}"#))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        count.load(Ordering::SeqCst),
        0,
        "nothing gets through without the secret"
    );

    let mut ok = connect(bridge.port, &origin).await.unwrap();
    ok.send(WsMessage::text(
        r#"{"type":"hello","secret":"right","v":1}"#,
    ))
    .await
    .unwrap();
    ok.send(WsMessage::text(r#"{"type":"ready","device_id":"x"}"#))
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[test]
fn the_page_starts_at_mosaics_volume() {
    let url = Bridge { port: 4000 }.page_url("abc", 0.25);
    assert_eq!(url, "http://127.0.0.1:4000/player#s=abc&v=0.250");
    assert!(
        !PAGE.contains("volume: 1.0"),
        "the player must not start at full volume"
    );
}
