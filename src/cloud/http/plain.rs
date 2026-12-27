//! On Linux: a server on this computer. All others need HTTPS (`secure.rs`).

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, TcpStream};

use super::{Ask, Failure, Piece, Stop};

pub(super) fn carry_out(ask: &Ask, stop: &Stop, tell: &mut dyn FnMut(Piece) -> bool) -> Result<(), Failure> {
    let address = &ask.address;
    if address.secure {
        return super::secure::carry_out(ask, stop, tell);
    }
    let failure = |error: std::io::Error| match error.kind() {
        ErrorKind::ConnectionRefused => Failure::NotReached,
        _ => Failure::Broken,
    };
    let mut stream = TcpStream::connect((address.host.as_str(), address.port)).map_err(failure)?;
    let closing = stream.try_clone().map_err(failure)?;
    if !stop.closes_with(move || drop(closing.shutdown(Shutdown::Both))) {
        return Err(Failure::Broken);
    }
    let mut head = format!("{} {}{} HTTP/1.0\r\nHost: {}\r\n", ask.method, address.path, ask.path, address.host);
    for (name, value) in &ask.headers {
        head += &format!("{name}: {value}\r\n");
    }
    head += &format!("Content-Length: {}\r\n\r\n", ask.body.len());
    stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&ask.body)).map_err(failure)?;

    let mut stream = BufReader::new(stream);
    let mut line = String::new();
    stream.read_line(&mut line).map_err(failure)?;
    let status = line.split(' ').nth(1).and_then(|status| status.parse().ok()).ok_or(Failure::Broken)?;
    let mut retry_after = None;
    loop {
        line.clear();
        if stream.read_line(&mut line).map_err(failure)? <= 2 {
            break;
        }
        if let Some(value) = line.to_lowercase().strip_prefix("retry-after:") {
            retry_after = value.trim().parse().ok();
        }
    }
    let mut going = tell(Piece::Head { status, retry_after });
    let mut buffer = [0; 8192];
    while going {
        match stream.read(&mut buffer).map_err(failure)? {
            0 => break,
            count => going = tell(Piece::Data(buffer[..count].to_vec())),
        }
    }
    Ok(())
}
