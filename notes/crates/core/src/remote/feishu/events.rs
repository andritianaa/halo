//! Knowing when a document changed on Feishu (docs/design/feishu-sync.md §2.3, §6.3).
//!
//! - [`Feed`]: a self-built app's (routes B and C) long connection: `POST /callback/ws/endpoint`
//!   with the app's id and secret gives a WebSocket address; frames on it are protobuf
//!   (`pbbp2.Frame`, as Feishu's SDKs speak it), events JSON inside, each answered with a
//!   frame of its own or Feishu sends it again. Feishu's own events, no server of ours.
//! - [`subscribe`]: a document's events are sent only once it is subscribed to, and only its
//!   owner or a manager may: the rest are polled.
//! - [`enable_url`]: the page on which the person (or their admin) adds the events to the app
//!   with one click, as lark-cli does it: no developer console.
//! - [`Poller`]: the fallback — a wiki node's or folder's children compared by `obj_edit_time`.

use super::api::{Api, Call, Class, s};
use super::auth::App;
use super::{Brand, Error, FeishuTree, Node, Parent, Result};
use crate::remote::{Http, Request};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::net::TcpStream;
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket, client::IntoClientRequest};

/// The events sync listens to.
pub const EVENTS: &[&str] = &["drive.file.edit_v1", "drive.file.title_updated_v1", "drive.file.trashed_v1", "drive.file.deleted_v1"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind { Edited, Renamed, Trashed, Deleted, Other(String) }

impl Kind {
    fn of(t: &str) -> Kind {
        match t { "drive.file.edit_v1" => Kind::Edited, "drive.file.title_updated_v1" => Kind::Renamed, "drive.file.trashed_v1" => Kind::Trashed, "drive.file.deleted_v1" => Kind::Deleted, o => Kind::Other(o.into()) }
    }
}

/// Something happened to a document (or a node, when polled).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    /// Feishu's event id (the same event may come twice), or made up by the poller.
    pub id: String,
    pub kind: Kind,
    /// The document's (file's) token; for a polled wiki node, its document's.
    pub token: String,
    pub file_type: String,
    /// Who did it (open ids), when Feishu says.
    pub by: Vec<String>,
    /// When (Unix seconds).
    pub at: u64,
}

/// A v2 event's JSON as an [`Event`].
pub fn parse_event(payload: &[u8]) -> Option<Event> {
    let v: Value = serde_json::from_slice(payload).ok()?;
    let (h, e) = (&v["header"], &v["event"]);
    let t = s(h, "event_type");
    if t.is_empty() { return None }
    let by = e["operator_id_list"].as_array().into_iter().flatten().filter_map(|o| o["open_id"].as_str().map(str::to_string)).collect();
    let ms: u64 = s(h, "create_time").parse().unwrap_or(0);
    Some(Event { id: s(h, "event_id"), kind: Kind::of(&t), token: s(e, "file_token"), file_type: s(e, "file_type"), by, at: ms / 1000 })
}

// ------------------------------------------------------------ subscribing

/// Asks Feishu to send `token`'s events to this app (as the signed-in user; owners and managers only).
pub fn subscribe(api: &Api, token: &str, file_type: &str) -> Result<()> {
    api.call(&Call::post(format!("/drive/v1/files/{token}/subscribe"), Class::Read).q("file_type", file_type).repeatable()).map(|_| ())
}

pub fn unsubscribe(api: &Api, token: &str, file_type: &str) -> Result<()> {
    api.call(&Call::new("DELETE", format!("/drive/v1/files/{token}/delete_subscribe"), Class::Read).q("file_type", file_type).repeatable()).map(|_| ())
}

pub fn subscribed(api: &Api, token: &str, file_type: &str) -> Result<bool> {
    Ok(api.call(&Call::get(format!("/drive/v1/files/{token}/get_subscribe"), Class::Read).q("file_type", file_type))?["is_subscribe"] == true)
}

/// The page that adds `events` to the app `app_id` (app-identity events) once the person confirms:
/// Feishu's launcher, its add-ons gzipped and base64url'd (lark-cli `cmd/event/console_url.go`).
pub fn enable_url(brand: Brand, app_id: &str, events: &[&str]) -> String {
    let addons = json!({ "events": { "items": { "tenant": events, "user": [] } } }).to_string();
    let b = gzip(addons.as_bytes());
    format!("{}/page/launcher?clientID={}&addons={}", brand.open(), super::api::enc(app_id), base64::Engine::encode(&base64::engine::general_purpose::URL_SAFE_NO_PAD, b))
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    out.extend(miniz_oxide::deflate::compress_to_vec(data, 6));
    out.extend(crc32(data).to_le_bytes());
    out.extend((data.len() as u32).to_le_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data { c ^= b as u32; for _ in 0..8 { c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 } } }
    !c
}

// ------------------------------------------------------------ the frames

/// `pbbp2.Frame`, Feishu's long-connection frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub seq: u64,
    pub log: u64,
    pub service: i32,
    /// 0 control (ping, pong), 1 data (events).
    pub method: i32,
    pub headers: Vec<(String, String)>,
    pub payload: Vec<u8>,
}

impl Frame {
    pub fn header(&self, k: &str) -> Option<&str> { self.headers.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str()) }

    pub fn encode(&self) -> Vec<u8> {
        fn varint(out: &mut Vec<u8>, mut v: u64) { loop { let b = (v & 0x7f) as u8; v >>= 7; if v == 0 { out.push(b); return } out.push(b | 0x80) } }
        fn bytes(out: &mut Vec<u8>, field: u64, b: &[u8]) { varint(out, field << 3 | 2); varint(out, b.len() as u64); out.extend_from_slice(b) }
        let mut o = vec![];
        for (f, v) in [(1, self.seq), (2, self.log), (3, self.service as i64 as u64), (4, self.method as i64 as u64)] { varint(&mut o, f << 3); varint(&mut o, v) }
        for (k, v) in &self.headers { let mut h = vec![]; bytes(&mut h, 1, k.as_bytes()); bytes(&mut h, 2, v.as_bytes()); bytes(&mut o, 5, &h) }
        if !self.payload.is_empty() { bytes(&mut o, 8, &self.payload) }
        o
    }

    pub fn decode(b: &[u8]) -> Option<Frame> {
        fn fields(mut b: &[u8]) -> Option<Vec<(u64, std::result::Result<u64, &[u8]>)>> {
            fn varint(b: &mut &[u8]) -> Option<u64> { let mut v = 0u64; for i in 0..10 { let (&x, rest) = b.split_first()?; *b = rest; v |= ((x & 0x7f) as u64) << (7 * i); if x & 0x80 == 0 { return Some(v) } } None }
            let mut out = vec![];
            while !b.is_empty() {
                let key = varint(&mut b)?;
                let val = match key & 7 {
                    0 => Ok(varint(&mut b)?),
                    2 => { let n = varint(&mut b)? as usize; if n > b.len() { return None } let (x, rest) = b.split_at(n); b = rest; Err(x) }
                    1 => { if b.len() < 8 { return None } b = &b[8..]; continue }
                    5 => { if b.len() < 4 { return None } b = &b[4..]; continue }
                    _ => return None,
                };
                out.push((key >> 3, val));
            }
            Some(out)
        }
        let text = |x: &[u8]| String::from_utf8_lossy(x).into_owned();
        let mut f = Frame::default();
        for (n, v) in fields(b)? {
            match (n, v) {
                (1, Ok(x)) => f.seq = x,
                (2, Ok(x)) => f.log = x,
                (3, Ok(x)) => f.service = x as i32,
                (4, Ok(x)) => f.method = x as i32,
                (5, Err(h)) => { let (mut k, mut val) = (String::new(), String::new()); for (hn, hv) in fields(h)? { match (hn, hv) { (1, Err(x)) => k = text(x), (2, Err(x)) => val = text(x), _ => {} } } f.headers.push((k, val)) }
                (8, Err(x)) => f.payload = x.to_vec(),
                _ => {}
            }
        }
        Some(f)
    }
}

// ------------------------------------------------------------ the long connection

/// How long one [`Feed::read`] waits for a frame.
pub const TICK: Duration = Duration::from_secs(5);

fn offline(e: impl std::fmt::Display) -> Error { Error::Offline(e.to_string()) }

/// The WebSocket address Feishu gives `app` for its events, and how often to ping.
pub fn endpoint(http: &dyn Http, app: &App) -> Result<(String, Duration)> {
    let body = json!({ "AppID": app.id, "AppSecret": app.secret }).to_string().into_bytes();
    let r = http.send(Request { method: "POST".into(), url: format!("{}/callback/ws/endpoint", app.brand.open()), headers: vec![("Content-Type".into(), "application/json".into()), ("locale".into(), "zh".into())], body: Some(body) })?;
    let v: Value = serde_json::from_slice(&r.body).map_err(|_| Error::Offline(format!("Feishu's event service answered HTTP {}", r.status)))?;
    let code = v["code"].as_i64().unwrap_or(-1);
    match code {
        0 => {}
        403 | 514 => return Err(Error::Auth(format!("Feishu refused this app's event connection: {}", s(&v, "msg")))),
        1 => return Err(Error::Offline("Feishu's event service is busy".into())),
        _ => return Err(Error::Other(format!("Feishu's event service said {code}: {}", s(&v, "msg")))),
    }
    let url = s(&v["data"], "URL");
    if url.is_empty() { return Err(Error::Other("Feishu gave no event address".into())) }
    let every = v["data"]["ClientConfig"]["PingInterval"].as_u64().filter(|n| *n > 0).unwrap_or(120);
    Ok((url, Duration::from_secs(every)))
}

/// A connection to `addr` the way sync's requests go (the person's proxies in turn, then
/// directly where allowed: [`crate::remote::proxy::route`]), as cloud sync's live feed does.
/// iOS: directly (its system proxy and VPN apply to sockets by themselves).
#[cfg(target_os = "ios")]
fn through(addr: &str) -> Result<TcpStream> { dial(addr) }
#[cfg(not(target_os = "ios"))]
fn through(addr: &str) -> Result<TcpStream> {
    use crate::remote::proxy;
    let attempt = |r: &proxy::Route| {
        let mut said = vec![];
        for way in r.ways() {
            match way.as_deref().map_or_else(|| dial(addr), |p| crate::remote::cloud::live::tunnel(p, addr)) {
                Ok(s) => return Ok(s),
                Err(e) => said.push(format!("{}: {e}", way.as_deref().unwrap_or("direct"))),
            }
        }
        Err(Error::Offline(format!("{addr}: {}", said.join("; "))))
    };
    attempt(&proxy::route()).or_else(|e| match proxy::refresh() { (r, true) => attempt(&r), _ => Err(e) })
}

fn dial(addr: &str) -> Result<TcpStream> {
    use std::net::ToSocketAddrs;
    let to = addr.to_socket_addrs().map_err(offline)?.next().ok_or_else(|| Error::Offline(format!("{addr}: no address")))?;
    TcpStream::connect_timeout(&to, Duration::from_secs(15)).map_err(offline)
}

/// A long connection open.
/// The last data frame as it came (tests record it as a fixture).
#[cfg(test)]
pub(crate) static RAW: std::sync::Mutex<Option<Vec<u8>>> = std::sync::Mutex::new(None);

pub struct Feed {
    ws: WebSocket<MaybeTlsStream<TcpStream>>,
    service: i32,
    ping_every: Duration,
    pinged: Instant,
    /// Events split over several frames, by message id, until all their parts are in.
    parts: HashMap<String, (Instant, Vec<Option<Vec<u8>>>)>,
}

/// Opens `app`'s long connection.
pub fn connect(http: &dyn Http, app: &App) -> Result<Feed> {
    let (url, ping_every) = endpoint(http, app)?;
    let q: HashMap<String, String> = url.split_once('?').map_or("", |(_, q)| q).split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
    let service = q.get("service_id").and_then(|v| v.parse().ok()).unwrap_or(0);
    let (scheme, rest) = url.split_once("://").ok_or_else(|| Error::Other("a bad event address".into()))?;
    let hostport = rest.split(['/', '?']).next().unwrap_or(rest);
    let addr = if hostport.contains(':') { hostport.to_string() } else { format!("{hostport}:{}", if scheme == "wss" { 443 } else { 80 }) };
    let req = url.as_str().into_client_request().map_err(|e| Error::Other(e.to_string()))?;
    let stream = through(&addr)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(20)));
    let (ws, _) = tungstenite::client_tls_with_config(req, stream, None, None).map_err(|e| match e {
        tungstenite::HandshakeError::Failure(tungstenite::Error::Http(r)) => {
            let say = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
            match say("Handshake-Status").as_str() {
                "514" | "403" => Error::Auth(format!("Feishu refused this app's event connection: {}", say("Handshake-Msg"))),
                st => Error::Offline(format!("event connection: HTTP {} {st} {}", r.status(), say("Handshake-Msg"))),
            }
        }
        e => offline(e),
    })?;
    let sock = match ws.get_ref() { MaybeTlsStream::Plain(s) => Some(s), MaybeTlsStream::Rustls(s) => Some(s.get_ref()), _ => None };
    if let Some(s) = sock { let _ = s.set_read_timeout(Some(TICK)); }
    let mut f = Feed { ws, service, ping_every, pinged: Instant::now(), parts: HashMap::new() };
    f.ping()?;
    Ok(f)
}

impl Feed {
    fn send(&mut self, f: &Frame) -> Result<()> { self.ws.send(Message::Binary(f.encode().into())).map_err(offline) }

    pub fn ping(&mut self) -> Result<()> {
        self.pinged = Instant::now();
        self.send(&Frame { service: self.service, method: 0, headers: vec![("type".into(), "ping".into())], ..Frame::default() })
    }

    /// The next event, or None when [`TICK`] passed without one (pinging when due). An error means
    /// the connection is gone: connect again (Feishu also closes it now and then by design).
    pub fn read(&mut self) -> Result<Option<Event>> {
        if self.pinged.elapsed() >= self.ping_every { self.ping()? }
        let msg = match self.ws.read() {
            Ok(m) => m,
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return Ok(None),
            Err(e) => return Err(offline(e)),
        };
        let b = match msg { Message::Binary(b) => b, Message::Close(_) => return Err(Error::Offline("Feishu closed the event connection".into())), _ => return Ok(None) };
        #[cfg(test)]
        if !b.is_empty() && Frame::decode(&b).is_some_and(|f| f.method != 0) { *RAW.lock().unwrap_or_else(|e| e.into_inner()) = Some(b.to_vec()) }
        let Some(mut frame) = Frame::decode(&b) else { return Ok(None) };
        if frame.method == 0 {
            if frame.header("type") == Some("pong") && let Ok(c) = serde_json::from_slice::<Value>(&frame.payload) && let Some(n) = c["PingInterval"].as_u64().filter(|n| *n > 0) { self.ping_every = Duration::from_secs(n) }
            return Ok(None);
        }
        let (sum, seq) = (frame.header("sum").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1), frame.header("seq").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0));
        let payload = if sum > 1 {
            let id = frame.header("message_id").unwrap_or_default().to_string();
            self.parts.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(10));
            let e = self.parts.entry(id.clone()).or_insert_with(|| (Instant::now(), vec![None; sum]));
            if seq < e.1.len() { e.1[seq] = Some(std::mem::take(&mut frame.payload)) }
            if e.1.iter().any(Option::is_none) { return Ok(None) }
            let (_, all) = self.parts.remove(&id).expect("just there");
            all.into_iter().flatten().flatten().collect::<Vec<u8>>()
        } else { std::mem::take(&mut frame.payload) };
        let event = (frame.header("type") == Some("event")).then(|| parse_event(&payload)).flatten();
        // Acknowledged, or Feishu sends it again.
        frame.headers.push(("biz_rt".into(), "0".into()));
        frame.payload = json!({ "code": 200, "headers": {}, "data": null }).to_string().into_bytes();
        self.send(&frame)?;
        Ok(event)
    }

    pub fn close(mut self) { let _ = self.ws.close(None); let _ = self.ws.flush(); }
}

// ------------------------------------------------------------ polling

/// Polls a tree for what changed since it last looked: per parent, each child's edit time and title.
#[derive(Default)]
pub struct Poller { seen: HashMap<String, HashMap<String, (u64, String, String)>> }

impl Poller {
    /// `parent`'s children under `root` compared with the last look: edited, renamed, gone (as
    /// deleted: it may have moved elsewhere, the tree sync tells). The first look only remembers.
    pub fn look(&mut self, tree: &dyn FeishuTree, root: &Parent, parent: &str, unix: u64) -> Result<Vec<Event>> {
        let now: HashMap<String, Node> = tree.children(root, parent)?.into_iter().map(|n| (n.token.clone(), n)).collect();
        let first = !self.seen.contains_key(parent);
        let before = self.seen.entry(parent.into()).or_default();
        let mut out = vec![];
        if !first {
            let ev = |kind: Kind, obj: &str, ft: &str| Event { id: format!("poll:{obj}:{unix}:{kind:?}"), kind, token: obj.into(), file_type: ft.into(), by: vec![], at: unix };
            for n in now.values() {
                let ft = super::tree::type_of(&n.kind);
                match before.get(&n.token) {
                    None => out.push(ev(Kind::Edited, &n.obj, ft)),
                    Some((edited, title, _)) => {
                        if *edited != n.edited { out.push(ev(Kind::Edited, &n.obj, ft)) }
                        if *title != n.title { out.push(ev(Kind::Renamed, &n.obj, ft)) }
                    }
                }
            }
            for (token, (_, _, obj)) in before.iter() { if !now.contains_key(token) { out.push(ev(Kind::Deleted, obj, "")) } }
        }
        *before = now.into_values().map(|n| (n.token, (n.edited, n.title, n.obj))).collect();
        out.sort_by(|a, b| a.token.cmp(&b.token));
        Ok(out)
    }
}
