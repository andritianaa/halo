//! A server on this PC that answers like a provider. The model asked for says how it behaves.
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::Duration,
};

/// The only key it accepts.
pub const KEY: &str = "mock-key";

pub struct Server {
    /// Give this as a custom address.
    pub address: String,
    /// The first line and headers of each request, in order.
    pub seen: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// It runs until the test ends.
    ///
    /// # Panics
    /// When no port is free.
    #[must_use]
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = format!("http://{}/v1", listener.local_addr().expect("its address"));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let log = Arc::clone(&log);
                std::thread::spawn(move || drop(serve(stream, &log)));
            }
        });
        Self { address, seen }
    }
}

fn serve(mut stream: TcpStream, log: &Mutex<Vec<String>>) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut bytes = Vec::new();
    let mut buffer = [0; 4096];
    let (head, body) = loop {
        let count = stream.read(&mut buffer)?;
        bytes.extend_from_slice(&buffer[..count]);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let length = head.lines().find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())?
            });
            if body.len() >= length.unwrap_or(0) {
                break (head.to_owned(), body.to_owned());
            }
        }
        if count == 0 {
            return Ok(());
        }
    };
    if let Ok(mut log) = log.lock() {
        log.push(head.clone());
    }
    let mut reply = |status: &str, kind: &str, body: &str| {
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nLocation: http://127.0.0.1:1/stolen\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    };
    let json = "application/json";
    if !head.contains(KEY) {
        return reply("401 Unauthorized", json, "{\"error\":{\"message\":\"no\"}}");
    }
    if head.starts_with("GET") {
        let list = r#"{"object":"list","data":[{"id":"normal"},{"id":"cut"},{"id":"slow"},{"id":"poor"},{"id":"busy"},{"id":"moved"},{"id":"maker/small-1","name":"Maker Small 1"},{"id":"maker/small-2","name":"Maker Small 2"},{"id":"maker/large-1","name":"Maker Large 1"},{"id":"maker/large-2","name":"Maker Large 2"},{"id":"maker/writer-1","name":"Maker Writer 1"},{"id":"maker/writer-2","name":"Maker Writer 2"}]}"#;
        return reply("200 OK", json, list);
    }
    let asks = |model: &str| body.contains(&format!("\"model\":\"{model}\""));
    if asks("poor") {
        return reply(
            "429 Too Many",
            json,
            "{\"error\":{\"code\":\"insufficient_quota\"}}",
        );
    }
    if asks("busy") {
        return reply("429 Too Many", json, "{}");
    }
    if asks("moved") {
        return reply("307 Temporary Redirect", json, "");
    }
    if !body.contains("\"stream\":true") {
        let whole = r#"{"choices":[{"message":{"content":"Hello."}}]}"#;
        return reply("200 OK", json, whole);
    }
    // No length: the end of the connection ends the answer, as when a line drops.
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"
    )?;
    let pause = if asks("slow") { 700 } else { 40 };
    for word in ["This ", "is ", "a ", "**better** ", "text."] {
        write!(
            stream,
            "data: {{\"choices\":[{{\"delta\":{{\"content\":\"{word}\"}}}}]}}\n\n"
        )?;
        stream.flush()?;
        std::thread::sleep(Duration::from_millis(pause));
        if asks("cut") && word == "a " {
            return Ok(());
        }
    }
    write!(
        stream,
        "data: {{\"choices\":[{{\"delta\":{{}},\"finish_reason\":\"stop\"}}]}}\n\ndata: [DONE]\n\n"
    )
}
