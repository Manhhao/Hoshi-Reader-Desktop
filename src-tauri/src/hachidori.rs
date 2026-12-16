use std::collections::HashMap;
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, State};
use tungstenite::client::IntoClientRequest;
use tungstenite::http::HeaderValue;
use tungstenite::protocol::Role;
use tungstenite::{Message, WebSocket};

use crate::Fallible;
use crate::dict::{self, LookupState};

const DEFAULT_PORT: u16 = 8771;
const ORIGIN: &str = "hoshi://hoshidicts";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);
const CHANGED_EVENT: &str = "hachidori://changed";

pub struct Hachidori {
    app: AppHandle,
    use_hachidori: AtomicBool,
    address: Mutex<String>,
    link: Mutex<Option<Arc<Link>>>,
}

impl Hachidori {
    pub(crate) fn new(app: AppHandle) -> Self {
        Self {
            app,
            use_hachidori: AtomicBool::new(false),
            address: Mutex::default(),
            link: Mutex::default(),
        }
    }

    pub(crate) fn use_hachidori(&self) -> bool {
        self.use_hachidori.load(Ordering::Relaxed)
    }

    pub(crate) fn dictionaries(&self) -> Option<Arc<dict::HachidoriState>> {
        let link = self.open_link()?;
        if let Some(state) = link.dictionaries.lock().unwrap().clone() {
            return Some(state);
        }
        let request = json!({ "target": "hoshidicts-worker", "type": "hd_state_read" });
        let state = Arc::new(self.fetch(request, "state")?);
        *link.dictionaries.lock().unwrap() = Some(Arc::clone(&state));
        Some(state)
    }

    pub(crate) fn styles(&self) -> HashMap<String, String> {
        let Some(link) = self.open_link() else {
            return HashMap::new();
        };
        if let Some(styles) = link.styles.lock().unwrap().clone() {
            return styles;
        }

        let request = json!({ "target": "hoshidicts-offscreen", "type": "hd_styles" });
        let Some(styles) = self.fetch::<Vec<Style>>(request, "styles") else {
            return HashMap::new();
        };
        let styles: HashMap<String, String> = styles
            .into_iter()
            .map(|style| (style.dictionary, style.styles))
            .collect();
        *link.styles.lock().unwrap() = Some(styles.clone());
        styles
    }

    pub(crate) fn generation(&self) -> Option<i64> {
        let link = self.link.lock().unwrap();
        *link.as_ref()?.generation.lock().unwrap()
    }

    pub(crate) fn fetch<T: DeserializeOwned>(&self, message: Value, field: &str) -> Option<T> {
        let mut response = self.request(message)?;
        serde_json::from_value(response[field].take()).ok()
    }

    fn request(&self, message: Value) -> Option<Value> {
        let link = self.open_link()?;
        let response = link.request(message);
        if response.is_none() {
            self.close_link(&link);
        }
        response
    }

    fn open_link(&self) -> Option<Arc<Link>> {
        let mut link = self.link.lock().unwrap();
        if link.as_ref().is_none_or(|open| open.is_closed()) {
            let address = self.address.lock().unwrap().clone();
            *link = Link::open(&address, self.app.clone()).ok();
        }
        link.clone()
    }

    fn close_link(&self, closing: &Arc<Link>) {
        closing.close();
        let mut link = self.link.lock().unwrap();
        if link.as_ref().is_some_and(|open| Arc::ptr_eq(open, closing)) {
            *link = None;
        }
    }
}

fn read_frame(socket: &mut WebSocket<TcpStream>) -> tungstenite::Result<Value> {
    loop {
        if let Message::Text(text) = socket.read()? {
            return Ok(serde_json::from_str(&text).unwrap_or_default());
        }
    }
}

#[derive(Deserialize)]
struct Style {
    dictionary: String,
    styles: String,
}

struct Link {
    writer: Mutex<WebSocket<TcpStream>>,
    replies: Mutex<HashMap<String, Sender<Value>>>,
    dictionaries: Mutex<Option<Arc<dict::HachidoriState>>>,
    styles: Mutex<Option<HashMap<String, String>>>,
    generation: Mutex<Option<i64>>,
    next_id: AtomicU64,
    is_closed: AtomicBool,
}

impl Link {
    fn open(address: &str, app: AppHandle) -> Fallible<Arc<Self>> {
        let address = address.trim();
        let address = if let Ok(ip) = address.parse::<std::net::Ipv6Addr>() {
            format!("[{ip}]:{DEFAULT_PORT}")
        } else if !address.contains(':') || address.ends_with(']') {
            format!("{address}:{DEFAULT_PORT}")
        } else {
            address.to_owned()
        };
        let socket_address = address.to_socket_addrs()?.next().ok_or("no address")?;
        let stream = TcpStream::connect_timeout(&socket_address, CONNECT_TIMEOUT)?;
        stream.set_read_timeout(Some(REPLY_TIMEOUT))?;

        let mut request = format!("ws://{address}/link").into_client_request()?;
        request
            .headers_mut()
            .insert("Origin", HeaderValue::from_static(ORIGIN));
        let (mut reader, _) = tungstenite::client(request, stream)?;
        let hello = json!({
            "kind": "hello",
            "protocol": 1,
            "name": "Hoshi Reader",
            "version": env!("CARGO_PKG_VERSION"),
            "capabilities": [],
        });
        reader.send(Message::text(hello.to_string()))?;
        while read_frame(&mut reader)?["kind"] != "hello" {}
        reader.get_ref().set_read_timeout(Some(IDLE_TIMEOUT))?;

        let writer = WebSocket::from_raw_socket(reader.get_ref().try_clone()?, Role::Client, None);
        let link = Arc::new(Self {
            writer: Mutex::new(writer),
            replies: Mutex::default(),
            dictionaries: Mutex::default(),
            styles: Mutex::default(),
            generation: Mutex::default(),
            next_id: AtomicU64::new(0),
            is_closed: AtomicBool::new(false),
        });
        let listener = link.clone();
        thread::spawn(move || listener.listen(reader, &app));
        Ok(link)
    }

    fn listen(&self, mut reader: WebSocket<TcpStream>, app: &AppHandle) {
        while let Ok(mut frame) = read_frame(&mut reader) {
            if frame["kind"] == "reply" {
                if let Some(generation) = frame["response"]["generation"].as_i64() {
                    *self.generation.lock().unwrap() = Some(generation);
                }
                let id = frame["id"].as_str().unwrap_or_default().to_string();
                if let Some(sender) = self.replies.lock().unwrap().remove(&id) {
                    sender.send(frame["response"].take()).ok();
                }
            } else if frame["kind"] == "ping" {
                self.send(json!({ "kind": "pong" })).ok();
            } else if frame["kind"] == "storage"
                && frame["changes"].get("dictionaryState").is_some()
            {
                *self.dictionaries.lock().unwrap() = None;
                *self.styles.lock().unwrap() = None;
                app.emit(CHANGED_EVENT, ()).ok();
            } else if frame["kind"] == "bye" {
                break;
            }
        }

        self.close();
        self.replies.lock().unwrap().clear();
        app.emit(CHANGED_EVENT, ()).ok();
    }

    fn request(&self, message: Value) -> Option<Value> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed).to_string();
        let (sender, receiver) = mpsc::channel();
        self.replies.lock().unwrap().insert(id.clone(), sender);

        let frame = json!({ "kind": "request", "id": id, "message": message });
        let received = self
            .send(frame)
            .ok()
            .and_then(|_| receiver.recv_timeout(REPLY_TIMEOUT).ok());
        self.replies.lock().unwrap().remove(&id);
        received
    }

    fn send(&self, frame: Value) -> tungstenite::Result<()> {
        self.writer
            .lock()
            .unwrap()
            .send(Message::text(frame.to_string()))
    }

    fn is_closed(&self) -> bool {
        self.is_closed.load(Ordering::Relaxed)
    }

    fn close(&self) {
        self.is_closed.store(true, Ordering::Relaxed);
        self.writer
            .lock()
            .unwrap()
            .get_ref()
            .shutdown(Shutdown::Both)
            .ok();
    }
}

#[tauri::command(async)]
pub fn set_hachidori(
    app: AppHandle,
    state: State<Hachidori>,
    lookup: State<LookupState>,
    use_hachidori: bool,
    hachidori_address: String,
) {
    state.use_hachidori.store(use_hachidori, Ordering::Relaxed);
    *state.address.lock().unwrap() = hachidori_address;
    if let Some(link) = state.link.lock().unwrap().take() {
        link.close();
    }

    if use_hachidori {
        dict::invalidate(&lookup);
    } else {
        dict::load_engine(&app);
    }
}
