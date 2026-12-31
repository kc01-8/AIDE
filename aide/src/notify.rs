//! Tells the desktop that an agent needs the user or is done, while they are in another window.

use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::Value;

const NAME: &str = "org.freedesktop.Notifications";
const PLACE: &str = "/org/freedesktop/Notifications";

/// A workspace and an agent in it.
pub type At = (usize, usize);

#[derive(Debug, Clone, PartialEq)]
pub enum Note {
    /// In place of the last one about that agent.
    Show { at: At, title: String, about: String, urgent: bool },
    Close(At),
}

/// `click` hears which agent's message was clicked. Ends when what this returns is dropped.
pub fn start(click: impl Fn(At) + Send + 'static) -> Sender<Note> {
    let (to, notes) = channel::<Note>();
    std::thread::spawn(move || {
        // Without anything on the desktop that shows them, there is nothing to do.
        let Ok(bus) = Connection::session() else { return };
        let Ok(desktop) = Proxy::new(&bus, NAME, PLACE, NAME) else { return };
        let ids: Arc<Mutex<HashMap<At, u32>>> = Arc::default();
        listen(&bus, ids.clone(), click);
        for note in notes {
            let mut ids = ids.lock().unwrap_or_else(|e| e.into_inner());
            match note {
                Note::Show { at, title, about, urgent } => {
                    let last = ids.get(&at).copied().unwrap_or(0);
                    let hints = HashMap::from([("desktop-entry", Value::from(crate::icon::APP)), ("urgency", Value::from(if urgent { 2u8 } else { 1 }))]);
                    let icon = crate::icon::APP;
                    let shown = desktop.call::<_, _, u32>("Notify", &("AIDE", last, icon, title, about, vec!["default", "Show"], hints, -1i32));
                    if let Ok(id) = shown {
                        ids.insert(at, id);
                    }
                }
                Note::Close(at) => {
                    if let Some(id) = ids.remove(&at) {
                        let _ = desktop.call::<_, _, ()>("CloseNotification", &(id,));
                    }
                }
            }
        }
        let _ = bus.close();
    });
    to
}

fn listen(bus: &Connection, ids: Arc<Mutex<HashMap<At, u32>>>, click: impl Fn(At) + Send + 'static) {
    let bus = bus.clone();
    std::thread::spawn(move || {
        let Ok(desktop) = Proxy::new(&bus, NAME, PLACE, NAME) else { return };
        let Ok(clicks) = desktop.receive_signal("ActionInvoked") else { return };
        for message in clicks {
            let Ok((id, _)) = message.body().deserialize::<(u32, String)>() else { continue };
            let at = ids.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(_, i)| **i == id).map(|(at, _)| *at);
            if let Some(at) = at {
                click(at);
            }
        }
    });
}
