use super::*;

#[test]
fn parses_percent_encoded_queries() {
    let q = parse_query("code=a%2Fb&state=xyz&error=");
    assert_eq!(q["code"], "a/b");
    assert_eq!(q["state"], "xyz");
    assert_eq!(q["error"], "");
}

#[tokio::test]
async fn serves_one_callback() {
    let listener = bind(0).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let client = tokio::spawn(async move {
        let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
        s.write_all(b"GET /callback?code=1&state=2 HTTP/1.1\r\nHost: x\r\n\r\n")
            .await
            .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).await.unwrap();
        out
    });
    let cb = wait_for_callback(&listener, "/callback").await.unwrap();
    assert_eq!(cb.params["code"], "1");
    cb.respond("Connected").await;
    assert!(client.await.unwrap().contains("Connected"));
}
