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
    SetMix {
        on: bool,
    },
    ToggleMute,
    SetMute {
        on: bool,
    },
    ToggleMonitor,
    SetMonitor {
        on: bool,
    },
    StopClips,
    PlayClip {
        id: usize,
    },
    PlayKey {
        key: String,
    },
    #[serde(skip)]
    List {
        reply: std::sync::mpsc::Sender<String>,
    },
    /// Mix, microphone, monitoring and playing clips, for live keys.
    #[serde(skip)]
    State {
        reply: std::sync::mpsc::Sender<String>,
    },
}

pub fn start(sender: Sender<Command>) {
    thread::Builder::new()
        .name("fono-control".into())
        .spawn(move || {
            let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else {
                return;
            };
            for stream in listener.incoming().flatten() {
                handle(stream, sender.clone());
            }
        })
        .ok();
}

fn handle(mut stream: TcpStream, sender: Sender<Command>) {
    let timeout = Some(std::time::Duration::from_secs(2));
    if stream.set_read_timeout(timeout).is_err() || stream.set_write_timeout(timeout).is_err() {
        return;
    }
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
    if body_len > 4096 {
        return;
    }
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
    let mut parts = head.split_whitespace();
    let method = parts.next();
    let path = parts.next();
    if head
        .lines()
        .any(|line| line.to_ascii_lowercase().starts_with("origin:"))
    {
        respond(&mut stream, 403, "local clients only");
        return;
    }
    if method == Some("GET") && matches!(path, Some("/clips" | "/state")) {
        let (reply, result) = std::sync::mpsc::channel();
        let query = if path == Some("/state") {
            Command::State { reply }
        } else {
            Command::List { reply }
        };
        if sender.try_send(query).is_ok()
            && let Ok(json) = result.recv_timeout(std::time::Duration::from_secs(2))
        {
            respond_json(&mut stream, &json);
        } else {
            respond(&mut stream, 503, "busy");
        }
        return;
    }
    if method != Some("POST")
        || path != Some("/command")
        || !head
            .to_ascii_lowercase()
            .contains("content-type: application/json")
    {
        respond(&mut stream, 405, "post json required");
        return;
    }
    match serde_json::from_str::<Command>(body) {
        Ok(command) => {
            if sender.try_send(command).is_err() {
                respond(&mut stream, 503, "busy");
                return;
            }
            respond(&mut stream, 202, "accepted");
        }
        Err(_) => respond(&mut stream, 400, "invalid command"),
    }
}

fn respond(stream: &mut TcpStream, status: u16, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        status,
        body.len(),
        body
    );
}

fn respond_json(stream: &mut TcpStream, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
}
