//! The analytics POST: one HTTP/1.0 POST with a JSON body over the update check's TLS path, answered by a fake
//! server on an in-memory pipe (never PostHog).

use crate::release::post_exchange;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

fn post(answer: &'static [u8], body: &[u8]) -> (std::io::Result<()>, String) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    rt.block_on(async {
        let (client, mut server) = tokio::io::duplex(64 * 1024);
        let serve = tokio::spawn(async move {
            let mut req = Vec::new();
            let mut buf = vec![0u8; 4096];
            // Read until the stated body has arrived.
            loop {
                let n = server.read(&mut buf).await.expect("request");
                req.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&req).into_owned();
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let len = head
                        .lines()
                        .find_map(|l| l.strip_prefix("Content-Length: "))
                        .and_then(|v| v.parse::<usize>().ok())
                        .expect("a length");
                    if rest.len() >= len || n == 0 {
                        break;
                    }
                }
            }
            let _ = server.write_all(answer).await;
            drop(server);
            String::from_utf8_lossy(&req).into_owned()
        });
        let got = post_exchange(client, "us.i.posthog.com", "/batch/", body).await;
        (got, serve.await.expect("server"))
    })
}

#[test]
fn posts_the_json_body_once() {
    let (got, sent) = post(
        b"HTTP/1.1 200 OK\r\nContent-Length: 15\r\n\r\n{\"status\":\"Ok\"}",
        br#"{"batch":[]}"#,
    );
    got.expect("a 200 is ok");
    assert!(sent.starts_with("POST /batch/ HTTP/1.0\r\n"), "{sent}");
    assert!(sent.contains("Host: us.i.posthog.com\r\n"), "{sent}");
    assert!(
        sent.contains("Content-Type: application/json\r\n"),
        "{sent}"
    );
    assert!(sent.contains("Content-Length: 12\r\n"), "{sent}");
    assert!(sent.ends_with("\r\n\r\n{\"batch\":[]}"), "{sent}");
}

#[test]
fn a_non_200_fails() {
    let (got, _) = post(b"HTTP/1.1 400 Bad Request\r\n\r\n", b"{}");
    assert!(got.is_err());
}
