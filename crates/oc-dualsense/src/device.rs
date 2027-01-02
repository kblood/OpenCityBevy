//! Finds a DualSense and writes to it from a thread of its own. The game only sends: a send never waits for the pad, and the thread
//! writes a report only when the value has changed. Nothing is written to any HID device but a DualSense (Sony's vendor id, and
//! product 0x0CE6 or the DualSense Edge's 0x0DF2).

use crate::report::{self, Output};
use hidapi::{BusType, HidApi, HidDevice};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub const SONY: u16 = 0x054c;
pub const DUALSENSE: u16 = 0x0ce6;
pub const DUALSENSE_EDGE: u16 = 0x0df2;

enum Message {
    Set(Output),
    Stop,
}

/// A DualSense that the game may ask things of. Dropping it leaves the pad at rest (see [`Output::REST`]) and waits for the thread.
pub struct Pad {
    tx: Sender<Message>,
    thread: Option<JoinHandle<()>>,
    connected: Arc<AtomicBool>,
    /// What was last sent, so that the game can ask for the same thing every frame and only a change goes on.
    last: Option<Output>,
}

impl Pad {
    /// Starts the thread. Never fails and never blocks: without HID, or without a pad, it simply does nothing.
    pub fn open() -> Pad {
        let (tx, rx) = mpsc::channel();
        let connected = Arc::new(AtomicBool::new(false));
        let flag = connected.clone();
        let thread = thread::Builder::new().name("dualsense".into()).spawn(move || run(rx, flag)).ok();
        Pad { tx, thread, connected, last: None }
    }

    /// A pad that writes nowhere, for tests: what is set comes out of the returned receiver, and the rest state comes last when it is
    /// dropped, as it does for a real pad. No HID device is opened.
    pub fn fake() -> (Pad, mpsc::Receiver<Output>) {
        let (tx, rx) = mpsc::channel::<Message>();
        let (out, seen) = mpsc::channel();
        let thread = thread::spawn(move || {
            for message in rx {
                match message {
                    Message::Set(o) if out.send(o).is_ok() => {}
                    _ => break,
                }
            }
        });
        (Pad { tx, thread: Some(thread), connected: Arc::new(AtomicBool::new(true)), last: None }, seen)
    }

    /// Whether a DualSense is there now, as far as the thread knows.
    pub fn connected(&self) -> bool {
        self.connected.load(Ordering::Relaxed)
    }

    /// Asks for `o`. Sends it only when it is not what was asked last; never waits.
    pub fn set(&mut self, o: Output) {
        if self.last != Some(o) {
            self.last = Some(o);
            let _ = self.tx.send(Message::Set(o));
        }
    }
}

impl Drop for Pad {
    fn drop(&mut self) {
        let _ = self.tx.send(Message::Set(Output::REST));
        let _ = self.tx.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Whether a device in the list is the one that takes the output report: the pad's gamepad collection, or any Bluetooth one.
fn wanted(vendor: u16, product: u16, usage: (u16, u16), bluetooth: bool) -> bool {
    vendor == SONY && (product == DUALSENSE || product == DUALSENSE_EDGE) && (usage == (0x01, 0x05) || bluetooth)
}

struct Link {
    device: HidDevice,
    bluetooth: bool,
    seq: u8,
}

impl Link {
    /// Writes `o`; false when the pad has gone.
    fn write(&mut self, o: &Output) -> bool {
        if self.bluetooth {
            let r = report::bluetooth(o, self.seq);
            self.seq = (self.seq + 1) & 0x0f;
            self.device.write(&r).is_ok()
        } else {
            self.device.write(&report::usb(o)).is_ok()
        }
    }
}

fn find(api: &mut HidApi) -> Option<Link> {
    let _ = api.refresh_devices();
    api.device_list().find_map(|info| {
        let bluetooth = matches!(info.bus_type(), BusType::Bluetooth);
        let usage = (info.usage_page(), info.usage());
        if !wanted(info.vendor_id(), info.product_id(), usage, bluetooth) {
            return None;
        }
        let device = api.open_path(info.path()).ok()?;
        Some(Link { device, bluetooth, seq: 0 })
    })
}

fn run(rx: Receiver<Message>, connected: Arc<AtomicBool>) {
    let Ok(mut api) = HidApi::new() else { return };
    let mut link: Option<Link> = None;
    let mut wanted_now = Output::REST;
    // What the pad was last given, so that a pad that is plugged in later gets the current state at once.
    let mut given: Option<Output> = None;
    let mut looked = Instant::now() - Duration::from_secs(10);
    loop {
        if link.is_none() && looked.elapsed() >= Duration::from_secs(1) {
            looked = Instant::now();
            link = find(&mut api);
            given = None;
            connected.store(link.is_some(), Ordering::Relaxed);
        }
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(Message::Set(o)) => wanted_now = o,
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => {
                if let Some(l) = link.as_mut() {
                    l.write(&Output::REST);
                }
                connected.store(false, Ordering::Relaxed);
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        if let Some(l) = link.as_mut()
            && given != Some(wanted_now)
        {
            if l.write(&wanted_now) {
                given = Some(wanted_now);
            } else {
                // Taken out of the port: look again in a second.
                link = None;
                connected.store(false, Ordering::Relaxed);
                looked = Instant::now();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_dualsense_is_written_to() {
        assert!(wanted(SONY, DUALSENSE, (1, 5), false));
        assert!(wanted(SONY, DUALSENSE_EDGE, (1, 5), false));
        assert!(wanted(SONY, DUALSENSE, (0x0c, 0x01), true), "Bluetooth reports carry no usage on some systems");
        assert!(!wanted(SONY, 0x09cc, (1, 5), false), "a DualShock 4 is not ours");
        assert!(!wanted(0x045e, DUALSENSE, (1, 5), false), "another maker's device with the same product number is not ours");
        assert!(!wanted(SONY, DUALSENSE, (0x0c, 0x01), false), "over USB only the gamepad collection takes the report");
    }
}
