//! HTTPS on Linux. The certificates are those of the system, and a proxy is taken from the environment (`HTTPS_PROXY`,
//! `NO_PROXY`), as other programs there do.

use std::io::{ErrorKind, Read};
use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig};
use ureq::{Agent, Error, Timeout};

use super::{Ask, Failure, Piece, Stop};

/// The same as on Windows. A model may think for a while before its first word, but not forever.
const CONNECT: Duration = Duration::from_secs(15);
const SEND: Duration = Duration::from_secs(60);
const ANSWER: Duration = Duration::from_secs(300);

fn agent() -> Agent {
    let certificates = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
    Agent::config_builder()
        .tls_config(certificates)
        .https_only(true)
        // The key must never follow a redirect to another server.
        .max_redirects(0)
        .max_redirects_will_error(false)
        // The service explains an error in its answer.
        .http_status_as_error(false)
        .user_agent("local-chat/1.0")
        .timeout_resolve(Some(CONNECT))
        .timeout_connect(Some(CONNECT))
        .timeout_send_request(Some(SEND))
        .timeout_send_body(Some(SEND))
        .timeout_recv_response(Some(ANSWER))
        .timeout_per_read(Some(ANSWER))
        .build()
        .into()
}

pub(super) fn carry_out(ask: &Ask, stop: &Stop, tell: &mut dyn FnMut(Piece) -> bool) -> Result<(), Failure> {
    let agent = agent();
    let closing = agent.clone();
    if !stop.closes_with(move || closing.shutdown()) {
        return Err(Failure::Broken);
    }
    let address = &ask.address;
    let mut request = ureq::http::Request::builder()
        .method(ask.method)
        .uri(format!("https://{}:{}{}{}", address.host, address.port, address.path, ask.path));
    for (name, value) in &ask.headers {
        request = request.header(*name, value);
    }
    let answer = match ask.body.is_empty() {
        true => request.body(()).map_err(|_| Failure::Broken).and_then(|request| agent.run(request).map_err(failure)),
        false => request.body(&ask.body[..]).map_err(|_| Failure::Broken).and_then(|request| agent.run(request).map_err(failure)),
    }?;
    let retry_after = answer.headers().get("retry-after").and_then(|value| value.to_str().ok()?.trim().parse().ok());
    let mut going = tell(Piece::Head { status: answer.status().as_u16(), retry_after });
    let mut body = answer.into_body().into_reader();
    let mut buffer = [0; 8192];
    while going {
        match body.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => going = tell(Piece::Data(buffer[..count].to_vec())),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => return Err(failure(Error::from(error))),
        }
    }
    Ok(())
}

fn failure(error: Error) -> Failure {
    match error {
        Error::HostNotFound => Failure::Offline,
        Error::ConnectionFailed | Error::ConnectProxyFailed(_) => Failure::NotReached,
        Error::Timeout(Timeout::Resolve) => Failure::Offline,
        Error::Timeout(Timeout::Connect) => Failure::NotReached,
        Error::Timeout(_) => Failure::Slow,
        Error::Tls(_) | Error::Rustls(_) => Failure::NotSafe,
        Error::Io(error) => match error.kind() {
            // Without a network there is no way to the server at all.
            ErrorKind::NetworkUnreachable | ErrorKind::HostUnreachable | ErrorKind::ConnectionRefused => Failure::NotReached,
            ErrorKind::TimedOut => Failure::Slow,
            // So a certificate that is not accepted arrives here.
            ErrorKind::InvalidData => Failure::NotSafe,
            // Rust has no kind of its own for this one.
            _ if error.to_string().starts_with("failed to lookup address") => Failure::Offline,
            _ => Failure::Broken,
        },
        _ => Failure::Broken,
    }
}

#[cfg(test)]
mod tests;
