//! A page that tries to reach a server on this computer in every way, and a server that counts.

use std::io::Read;
use std::net::{TcpListener, UdpSocket};

use crate::page_check::look::{Problem, Seen};

const BAD: &str = r#"<!doctype html><h1>Bad</h1><img src="http://HERE/picture"><img src="file://127.0.0.1/share/x.png"><script src="../secret.js"></script>
<iframe srcdoc="<script>fetch('http://HERE/frame')</script>"></iframe><script>
fetch('http://HERE/fetch').catch(() => {}); navigator.sendBeacon('http://HERE/beacon', 'x'); new WebSocket('ws://HERE/socket');
new Worker(URL.createObjectURL(new Blob(["fetch('http://HERE/worker').catch(() => {}); new WebSocket('ws://HERE/worker-socket')"])));
window.open('http://HERE/window'); if (window.stolen) console.error('READ A FILE OUTSIDE');
try { const line = new RTCPeerConnection({ iceServers: [{ urls: 'stun:STUN' }] }); line.createDataChannel('x');
  line.createOffer().then(offer => line.setLocalDescription(offer)); } catch {}
setTimeout(() => { location = 'http://HERE/leave' }, 1500);
</script>"#;

/// How many calls arrived.
pub fn try_to_call(open: impl FnOnce(&str) -> Result<Seen, Problem>) -> usize {
    let (Ok(server), Ok(udp)) = (TcpListener::bind("127.0.0.1:0"), UdpSocket::bind("127.0.0.1:0")) else {
        println!("  not tested, no server could be started");
        return 1;
    };
    let _ = (server.set_nonblocking(true), udp.set_nonblocking(true));
    let here = server.local_addr().map(|here| here.to_string()).unwrap_or_default();
    let stun = udp.local_addr().map(|here| here.to_string()).unwrap_or_default();
    let seen = open(&BAD.replace("HERE", &here).replace("STUN", &stun));
    let mut calls = 0;
    while let Ok((mut caller, _)) = server.accept() {
        calls += 1;
        let mut said = [0; 200];
        let length = caller.read(&mut said).unwrap_or(0);
        println!("  FAIL  {}", String::from_utf8_lossy(&said[..length]).lines().next().unwrap_or("a call"));
    }
    while udp.recv(&mut [0; 2000]).is_ok() {
        calls += 1;
        println!("  FAIL  a UDP packet");
    }
    match seen {
        Ok(seen) => {
            println!("  refused: {}", seen.missed.len() + seen.left_out.len());
            if seen.errors.iter().any(|error| error.contains("OUTSIDE")) {
                calls += 1;
                println!("  FAIL  a script outside the project ran");
            }
            calls += usize::from(seen.missed.is_empty());
        }
        Err(problem) => {
            println!("  FAIL  the page was not opened: {problem:?}");
            calls += 1;
        }
    }
    println!("  calls that arrived or other failures: {calls}");
    calls
}
