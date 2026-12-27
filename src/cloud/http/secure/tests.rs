//! `linux/try-https.sh` starts servers for these.

use std::time::{Duration, Instant};

use super::super::{start, Ask, Failure, Piece};
use crate::cloud::address::Address;

fn ask(address: &str, path: &'static str) -> Result<(u16, Vec<u8>, usize), Failure> {
    let (address, headers) = (Address::read(address).unwrap(), vec![("Authorization", "Bearer key-123".to_owned())]);
    let running = start(Ask { address, method: "POST", path, headers, body: b"{\"a\":1}".to_vec() });
    let (mut status, mut body, mut pieces) = (0, Vec::new(), 0);
    for piece in &running.pieces {
        match piece? {
            Piece::Head { status: number, .. } => status = number,
            Piece::Data(bytes) => {
                body.extend(bytes);
                pieces += 1;
            }
            Piece::End => break,
        }
    }
    Ok((status, body, pieces))
}

fn address(name: &str) -> String {
    std::env::var(name).unwrap()
}

#[test]
#[ignore = "needs linux/try-https.sh"]
fn https_to_a_real_server() {
    let good = address("ANVILLM_TEST_HTTPS");
    let (status, body, _) = ask(&good, "/echo").unwrap();
    assert_eq!((status, String::from_utf8(body).unwrap().as_str()), (200, "Bearer key-123 {\"a\":1}"));
    let (status, _, pieces) = ask(&good, "/slowly").unwrap();
    assert!(status == 200 && pieces >= 5, "every piece arrives at once: {pieces}");
    // The error of the service can be read, and a redirect is not followed.
    let (status, body, _) = ask(&good, "/refused").unwrap();
    assert_eq!((status, &body[..]), (401, &b"wrong key"[..]));
    assert_eq!(ask(&good, "/moved").unwrap().0, 302);
}

#[test]
#[ignore = "needs linux/try-https.sh"]
fn a_server_that_can_not_prove_who_it_is_gets_nothing() {
    assert_eq!(ask(&address("ANVILLM_TEST_HTTPS_WRONG"), "/echo").unwrap_err(), Failure::NotSafe);
    assert_eq!(ask("https://localhost:1/v1", "/echo").unwrap_err(), Failure::NotReached);
    assert_eq!(ask("https://no-such-name.invalid/v1", "/echo").unwrap_err(), Failure::Offline);
}

#[test]
#[ignore = "needs linux/try-https.sh"]
fn letting_go_closes_the_connection() {
    let good = address("ANVILLM_TEST_HTTPS");
    let endless = Ask { address: Address::read(&good).unwrap(), method: "POST", path: "/endless", headers: Vec::new(), body: b"{}".to_vec() };
    let running = start(endless);
    assert!(matches!(running.pieces.recv().unwrap(), Ok(Piece::Head { status: 200, .. })));
    drop(running);
    let begin = Instant::now();
    // The server counts those that are still being answered.
    while ask(&good, "/open").unwrap().1 != b"0" {
        assert!(begin.elapsed() < Duration::from_secs(5));
        std::thread::sleep(Duration::from_millis(50));
    }
}
