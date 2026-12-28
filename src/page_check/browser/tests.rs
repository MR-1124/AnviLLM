use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

use sha2::{Digest, Sha256};

use super::*;

/// A ZIP file with these files, not packed.
fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    let (mut all, mut list) = (Vec::new(), Vec::new());
    let number = |number: usize| (number as u32).to_le_bytes();
    let short = |number: usize| (number as u16).to_le_bytes();
    for (name, text) in files {
        let sizes = [number(text.len()), number(text.len())].concat();
        let at = number(all.len());
        all.extend([b"PK\x03\x04", &[0; 14][..], &sizes, &short(name.len()), &[0; 2], name.as_bytes(), text.as_bytes()].concat());
        list.extend([b"PK\x01\x02", &[0; 16][..], &sizes, &short(name.len()), &[0; 12], &at, name.as_bytes()].concat());
    }
    let (size, at, count) = (number(list.len()), number(all.len()), short(files.len()));
    all.extend(list);
    all.extend([b"PK\x05\x06", &[0; 4][..], &count, &count, &size, &at, &[0; 2]].concat());
    all
}

/// The first answer breaks off in the middle. Gives the parts that were asked for.
fn serve(file: Vec<u8>) -> (Source, Arc<Mutex<Vec<usize>>>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let source = Source {
        version: "2.0",
        address: format!("http://{}/small.zip", server.local_addr().unwrap()),
        bytes: file.len() as u64,
        sha256: Sha256::digest(&file).iter().map(|byte| format!("{byte:02x}")).collect(),
        program: "browser",
    };
    let notes = asked.clone();
    std::thread::spawn(move || {
        for stream in server.incoming() {
            let mut stream = stream.unwrap();
            let lines = BufReader::new(stream.try_clone().unwrap()).lines().map(Result::unwrap);
            let head: Vec<String> = lines.take_while(|line| !line.is_empty()).collect();
            let from = head.iter().find_map(|line| line.strip_prefix("Range: bytes=")?.strip_suffix('-')?.parse().ok());
            let first = notes.lock().unwrap().is_empty();
            notes.lock().unwrap().push(from.unwrap_or(0));
            let status = if from.is_some() { "206 Partial Content" } else { "200 OK" };
            let end = if first { file.len() / 2 } else { file.len() };
            let _ = write!(stream, "HTTP/1.0 {status}\r\n\r\n");
            let _ = stream.write_all(&file[from.unwrap_or(0)..end]);
        }
    });
    (source, asked)
}

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("anvillm-browser-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

const FILES: [(&str, &str); 3] = [("small/browser", "new"), ("small/locales/sv.pak", "hej"), ("small/locales/en-US.pak", "hello")];

#[test]
fn it_goes_on_after_a_broken_connection_and_takes_the_old_ones_place() {
    let ((source, asked), folder) = (serve(zip(&FILES)), folder("resume"));
    std::fs::create_dir_all(folder.join("1.0")).unwrap();
    std::fs::write(folder.join("1.0/browser"), "old").unwrap();
    assert_eq!(kept(&folder, &source), Kept::Older(folder.join("1.0/browser")));

    let problem = get(&folder, &source, &mut |_, _| true).unwrap_err();
    assert!(problem.contains("was lost"), "{problem}");
    assert_eq!(kept(&folder, &source), Kept::Older(folder.join("1.0/browser")), "the old one stays until then");
    get(&folder, &source, &mut |_, _| true).unwrap();
    assert_eq!(*asked.lock().unwrap(), [0, source.bytes as usize / 2]);

    assert_eq!(kept(&folder, &source), Kept::Ready(folder.join("2.0/browser")));
    assert_eq!(std::fs::read_to_string(folder.join("2.0/browser")).unwrap(), "new");
    assert!(folder.join("2.0/locales/en-US.pak").is_file() && !folder.join("2.0/locales/sv.pak").exists());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1, "nothing else is left");
    remove(&folder).unwrap();
    assert_eq!(kept(&folder, &source), Kept::Nothing);
    remove(&folder).unwrap();
}

#[test]
fn a_file_that_is_not_the_right_one_is_never_unpacked() {
    let ((mut source, _), folder) = (serve(zip(&FILES)), folder("damaged"));
    source.sha256 = "0".repeat(64);
    assert!(get(&folder, &source, &mut |_, _| true).is_err());
    assert_eq!(kept(&folder, &source), Kept::Part(source.bytes / 2));
    let problem = get(&folder, &source, &mut |_, _| true).unwrap_err();
    assert!(problem.contains("damaged"), "{problem}");
    assert_eq!(kept(&folder, &source), Kept::Nothing);
    remove(&folder).unwrap();
}

#[test]
fn the_user_can_stop_it() {
    let ((source, _), folder) = (serve(zip(&FILES)), folder("stop"));
    assert_eq!(get(&folder, &source, &mut |_, _| false).unwrap_err(), fetch::STOPPED);
    assert!(matches!(kept(&folder, &source), Kept::Nothing | Kept::Part(_)));
    remove(&folder).unwrap();
}

#[test]
fn it_can_be_stopped_while_the_server_says_nothing() {
    let (mut source, folder) = (serve(zip(&FILES)).0, folder("silent"));
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    source.address = format!("http://{}/small.zip", server.local_addr().unwrap());
    let (send, ended) = std::sync::mpsc::channel();
    let place = folder.clone();
    std::thread::spawn(move || send.send(get(&place, &source, &mut |_, _| false)));
    let (connection, _) = server.accept().unwrap();
    let result = ended.recv_timeout(std::time::Duration::from_secs(5)).expect("it waits for the server");
    assert_eq!(result.unwrap_err(), fetch::STOPPED);
    drop(connection);
    let _ = std::fs::remove_dir_all(folder);
}

/// The real file, loaded before: `ANVILLM_BROWSER_ZIP`.
#[test]
#[ignore = "needs the real file"]
fn the_real_file_is_the_one_that_is_meant() {
    let (source, folder) = (ours(), folder("real"));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(std::env::var("ANVILLM_BROWSER_ZIP").unwrap(), folder.join(fetch::part(&source))).unwrap();
    get(&folder, &source, &mut |_, _| true).unwrap();
    assert_eq!(kept(&folder, &source), Kept::Ready(folder.join(source.version).join(source.program)));
    remove(&folder).unwrap();
}
