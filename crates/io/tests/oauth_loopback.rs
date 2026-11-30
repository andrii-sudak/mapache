//! The OAuth sign-in's local redirect: a browser's callback reaches the
//! app on 127.0.0.1 (binds port 8765, so not alongside a running app).

use std::io::Write;
use std::time::Duration;

use mapache_io::osm_auth::{start, wait_for_code, Server, REDIRECT_PORT};

fn get(query: &str) -> String {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", REDIRECT_PORT)).unwrap();
    write!(s, "GET /callback?{query} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    let mut resp = String::new();
    std::io::Read::read_to_string(&mut s, &mut resp).unwrap();
    resp
}

/// One test, as both bind the same port.
#[test]
fn loopback_roundtrip() {
    let p = start(&Server::dev(), "id").unwrap();
    // The state the browser carries back: the one in the sign-in address.
    let state = p.url.split(['?', '&']).find_map(|kv| kv.strip_prefix("state=")).expect("state in the address").to_string();
    let h = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        // Answers that aren't this sign-in's don't end it: another state,
        // or a code without one.
        let stray = [get("code=X&state=someone-else"), get("error=access_denied&state=someone-else"), get("code=X")];
        (stray, get(&format!("code=CODE42&state={state}")))
    });
    let code = wait_for_code(&p, Duration::from_secs(5), || false).unwrap();
    assert_eq!(code, "CODE42");
    let (stray, answer) = h.join().unwrap();
    assert!(stray.iter().all(|r| r.contains("not the answer")), "{stray:?}");
    assert!(answer.contains("Signed in"));

    // A refusal without any state ends it at once (some servers leave the
    // state out of their errors).
    let p = start(&Server::dev(), "id").unwrap();
    let h = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(200));
        get("error=access_denied")
    });
    let t0 = std::time::Instant::now();
    let err = wait_for_code(&p, Duration::from_secs(5), || false).unwrap_err();
    assert!(err.contains("access_denied") && t0.elapsed() < Duration::from_secs(4), "{err}");
    assert!(h.join().unwrap().contains("Sign-in failed"));
}
