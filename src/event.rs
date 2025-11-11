use std::sync::mpsc::{self, Sender, Receiver};
use once_cell::sync::Lazy;
use std::sync::Mutex;

pub static EVENT_TX: Lazy<Mutex<Sender<Event>>> = Lazy::new(|| {
    let (tx, rx) = mpsc::channel::<Event>();
    *EVENT_RX.lock().unwrap() = Some(rx);
    Mutex::new(tx)
});

pub static EVENT_RX: Lazy<Mutex<Option<Receiver<Event>>>> = Lazy::new(|| {
    Mutex::new(None)
});

#[derive(Debug, Clone)]
pub enum Event {
    Click,
    Resize(u32, u32),
    Custom(String),
}

pub fn send_event(event: Event) {
    if let Ok(tx) = EVENT_TX.lock() {
        let _ = tx.send(event);
    }
}

pub fn try_receive_event() -> Option<Event> {
    if let Ok(rx_lock) = EVENT_RX.lock() {
        if let Some(rx) = &*rx_lock {
            return rx.try_recv().ok();
        }
    }
    None
}

fn main() {
    send_event(Event::Click);
    send_event(Event::Custom("Hello".into()));

    while let Some(event) = try_receive_event() {
        println!("Got event: {:?}", event);
    }
}
