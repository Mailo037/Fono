use async_channel::Sender;
use serde::Deserialize;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    thread,
};

pub const PORT: u16 = 47832;

#[derive(Debug, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    ToggleMix,
    ToggleMute,
    ToggleMonitor,
    StopClips,
    PlayClip { id: usize },
}

pub fn start(sender: Sender<Command>) {
    thread::Builder::new()
        .name("fono-control".into())
        .spawn(move || {
            let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else {
                return;
            };
            for stream in listener.incoming().flatten() {
                let sender = sender.clone();
                thread::spawn(move || handle(stream, sender));
            }
        })
        .ok();
}

fn handle(mut stream: TcpStream, sender: Sender<Command>) {
    let mut request = Vec::new();
    let mut chunk = [0u8; 4096];
    let body_len = loop {
        let Ok(n) = stream.read(&mut chunk) else {
            return;
        };
        if n == 0 {
            return;
        }
        request.extend_from_slice(&chunk[..n]);
        if let Some(header_end) = request.windows(4).position(|w| w == b"\r\n\r\n") {
            let header = String::from_utf8_lossy(&request[..header_end]);
            break header
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().ok())
                        .flatten()
                })
                .unwrap_or(0);
        }
        if request.len() > 16 * 1024 {
            return;
        }
    };
    let header_end = request.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    while request.len() < header_end + 4 + body_len {
        let Ok(n) = stream.read(&mut chunk) else {
            return;
        };
        if n == 0 {
            return;
        }
        request.extend_from_slice(&chunk[..n]);
    }
    let text = String::from_utf8_lossy(&request);
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        respond(&mut stream, 400, "bad request");
        return;
    };
    let method = head.split_whitespace().next().unwrap_or("");
    if method != "POST"
        || !head
            .to_ascii_lowercase()
            .contains("content-type: application/json")
    {
        respond(&mut stream, 405, "post json required");
        return;
    }
    match serde_json::from_str::<Command>(body) {
        Ok(command) => {
            let _ = sender.send_blocking(command);
            respond(&mut stream, 202, "accepted");
        }
        Err(_) => respond(&mut stream, 400, "invalid command"),
    }
}

fn respond(stream: &mut TcpStream, status: u16, body: &str) {
    let _ = write!(stream, "HTTP/1.1 {}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", status, body.len(), body);
}
