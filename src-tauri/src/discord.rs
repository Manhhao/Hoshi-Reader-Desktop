use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use discord_rich_presence::activity::{Activity, ActivityType, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use serde::Deserialize;

const CLIENT_ID: &str = "1570302832077447388";
const RETRY: Duration = Duration::from_secs(15);

static SENDER: OnceLock<Sender<Option<Presence>>> = OnceLock::new();

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    details: String,
    state: Option<String>,
    #[serde(default)]
    listening: bool,
    started_at: i64,
    ends_at: Option<i64>,
}

fn activity(presence: &Presence) -> Activity<'_> {
    let mut activity = Activity::new().details(presence.details.as_str());
    if let Some(state) = &presence.state {
        activity = activity.state(state.as_str());
    }
    if presence.listening {
        activity = activity.activity_type(ActivityType::Listening);
    }
    let timestamps = Timestamps::new().start(presence.started_at);
    activity.timestamps(match presence.ends_at {
        Some(end) => timestamps.end(end),
        None => timestamps,
    })
}

fn connect(presence: &Presence) -> Option<DiscordIpcClient> {
    let mut client = DiscordIpcClient::new(CLIENT_ID);
    client.connect().ok()?;
    client.set_activity(activity(presence)).ok()?;
    Some(client)
}

fn run(receiver: Receiver<Option<Presence>>) {
    let mut presence = None;
    let mut client: Option<DiscordIpcClient> = None;
    loop {
        match receiver.recv_timeout(RETRY) {
            Ok(next) => presence = next,
            Err(RecvTimeoutError::Timeout) if client.is_some() => continue,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        match &presence {
            None => {
                if let Some(mut client) = client.take() {
                    let _ = client.close();
                }
            }
            Some(presence) => {
                if !client
                    .as_mut()
                    .is_some_and(|client| client.set_activity(activity(presence)).is_ok())
                {
                    client = connect(presence);
                }
            }
        }
    }
}

#[tauri::command]
pub fn discord_presence(presence: Option<Presence>) {
    let sender = SENDER.get_or_init(|| {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || run(receiver));
        sender
    });
    let _ = sender.send(presence);
}
