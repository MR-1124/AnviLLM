use std::io::{Read, Write};
use std::net::TcpListener;

use super::version::Version;
use super::{ask, compare};

/// A server on this computer that gives one answer. Returns what the program asked, too.
fn asks(answer: &'static str) -> (Result<Version, String>, String) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/releases/latest", server.local_addr().unwrap());
    let thread = std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let (mut asked, mut buffer) = (Vec::new(), [0; 4096]);
        while !asked.ends_with(b"\r\n\r\n") {
            let count = stream.read(&mut buffer).unwrap();
            assert!(count > 0, "the question broke off");
            asked.extend(&buffer[..count]);
        }
        stream.write_all(answer.as_bytes()).unwrap();
        String::from_utf8(asked).unwrap()
    });
    let found = ask::newest(&address);
    (found, thread.join().unwrap())
}

#[test]
fn versions_are_compared_as_numbers() {
    let read = |text| Version::read(text).unwrap();
    assert!(read("v0.42.10") > read("0.42.9") && read("1.0") > read("0.99.9"));
    assert_eq!(read("v0.43").to_string(), "0.43.0");
    for wrong in ["", "v", "newest", "0.43.0-test", "1.2.3.4", "0..1", "0.43.0\nhello"] {
        assert_eq!(Version::read(wrong), None, "{wrong}");
    }
}

#[test]
fn only_a_newer_version_offers_the_page() {
    let after = |newest| compare("0.42.0", Ok(Version::read(newest).unwrap()));
    assert!(after("v0.43.0").newer);
    assert!(!after("v0.42.0").newer && !after("v0.41.0").newer);
    let failed = compare("0.42.0", Err("Why".to_owned()));
    assert_eq!((failed.about.as_str(), failed.newer), ("Why", false));
}

#[test]
fn the_question_says_nothing_about_the_user() {
    let (found, asked) = asks("HTTP/1.1 200 OK\r\nContent-Length: 40\r\nConnection: close\r\n\r\n{\"tag_name\":\"v9.8.7\",\"html_url\":\"evil\"}\n");
    assert_eq!(found, Ok(Version::read("9.8.7").unwrap()));
    assert!(asked.starts_with("GET /releases/latest HTTP/1."), "{asked}");
    let names: Vec<_> = asked.lines().skip(1).filter_map(|line| line.split_once(':')).map(|(name, _)| name.to_lowercase()).collect();
    let known = ["host", "accept", "accept-encoding", "user-agent", "connection", "content-length"];
    assert!(names.iter().all(|name| known.contains(&name.as_str())), "{asked}");
    assert!(!asked.contains(env!("CARGO_PKG_VERSION")), "{asked}");
}

#[test]
fn a_bad_answer_is_told_in_plain_words() {
    let limit = asks("HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").0;
    assert!(limit.unwrap_err().contains("Try again in an hour"));
    let page = asks("HTTP/1.1 200 OK\r\nContent-Length: 6\r\nConnection: close\r\n\r\n<html>").0;
    assert!(page.unwrap_err().contains("unexpected answer"));
    // Nobody listens there.
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    assert!(ask::newest(&format!("http://{gone}/")).unwrap_err().contains("can't be reached"));
}
