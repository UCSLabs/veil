//! The cameras, microphones and speakers on this machine, and which ones you chose.
//!
//! Purpose: one list per kind for the pre-join pickers, read from `veil-media`. A choice of
//! `None` means the default: the first camera, and the system's default microphone and speaker
//! (on Windows, the default communications devices).
//!
//! Invariants:
//! - Listing never fails the screen: a device kind that cannot be listed comes back empty, and
//!   the picker then offers only the default.
//! - Names and ids stay on this device; nothing about them is sent.
//! - [`Watch`] reads on a worker thread, one at a time, so a slow driver never holds up the
//!   interface or piles up threads.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};

/// One device as a picker shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub id: String,
}

#[derive(Clone, Debug, Default)]
pub struct DeviceLists {
    pub cameras: Vec<Device>,
    pub mics: Vec<Device>,
    pub speakers: Vec<Device>,
}

/// Your choice per kind; `None` is the default device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub camera: Option<String>,
    pub mic: Option<String>,
    pub speaker: Option<String>,
}

impl DeviceLists {
    /// Reads every list now. Takes a moment; call it when a screen opens, not every frame.
    pub fn load() -> Self {
        let cameras = veil_media::platform::cameras()
            .unwrap_or_default()
            .into_iter()
            .map(|c| Device {
                name: c.name,
                id: c.id,
            })
            .collect();
        let audio = |list: Result<Vec<veil_media::platform::AudioDevice>, _>| {
            list.unwrap_or_default()
                .into_iter()
                .map(|d| Device {
                    name: d.name,
                    id: d.id,
                })
                .collect()
        };
        Self {
            cameras,
            mics: audio(veil_media::platform::microphones()),
            speakers: audio(veil_media::platform::speakers()),
        }
    }
}

/// Reads the lists again every so often while they are on screen, for a device plugged in or
/// pulled out.
pub struct Watch {
    /// The time between two reads, and before the first: opening a list reads it already.
    pub(crate) every: Duration,
    pub(crate) load: fn() -> DeviceLists,
    /// When the lists came on screen, or were last read. `None` while they are off it.
    since: Option<Instant>,
    reading: Option<Receiver<DeviceLists>>,
}

impl Default for Watch {
    fn default() -> Self {
        Self {
            every: Duration::from_secs(2),
            load: DeviceLists::load,
            since: None,
            reading: None,
        }
    }
}

impl Watch {
    /// Call it every frame. Gives new lists when a read has finished while they are `shown`.
    pub fn tick(&mut self, shown: bool) -> Option<DeviceLists> {
        if !shown {
            self.since = None;
            return None;
        }
        let read = match self.reading.as_ref().map(Receiver::try_recv) {
            Some(Err(TryRecvError::Empty)) => return None,
            Some(Ok(lists)) => {
                self.reading = None;
                // What was read for a panel that has closed since is old by now.
                self.since.map(|_| lists)
            }
            Some(Err(TryRecvError::Disconnected)) | None => {
                self.reading = None;
                None
            }
        };
        if read.is_some() {
            self.since = Some(Instant::now());
            return read;
        }
        if self.since.get_or_insert_with(Instant::now).elapsed() >= self.every {
            self.since = Some(Instant::now());
            let (send, receive) = channel();
            let load = self.load;
            let worker = std::thread::Builder::new().name("veil-devices".into());
            // Nobody waits for it: if the app has gone, the send fails and the thread ends. If it
            // cannot start, the next turn tries again.
            if worker.spawn(move || send.send(load())).is_ok() {
                self.reading = Some(receive);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_microphone() -> DeviceLists {
        let mics = vec![Device {
            name: "Headset".into(),
            id: "m1".into(),
        }];
        DeviceLists {
            mics,
            ..DeviceLists::default()
        }
    }

    fn watch(every: Duration) -> Watch {
        Watch {
            every,
            load: one_microphone,
            ..Watch::default()
        }
    }

    fn wait(watch: &mut Watch) -> DeviceLists {
        let start = Instant::now();
        loop {
            if let Some(lists) = watch.tick(true) {
                return lists;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "never read");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn lists_on_screen_are_read_again_and_again() {
        let mut watch = watch(Duration::ZERO);
        for _ in 0..2 {
            assert_eq!(wait(&mut watch).mics[0].name, "Headset");
        }
    }

    #[test]
    fn nothing_is_read_off_screen_or_before_its_time() {
        let mut hidden = watch(Duration::ZERO);
        assert!(hidden.tick(false).is_none() && hidden.reading.is_none());
        let mut early = watch(Duration::from_secs(3600));
        assert!(early.tick(true).is_none() && early.reading.is_none());
    }

    #[test]
    fn a_read_for_a_panel_that_closed_is_dropped() {
        let mut watch = watch(Duration::ZERO);
        assert!(watch.tick(true).is_none());
        let (send, receive) = channel();
        watch.reading = Some(receive);
        assert!(watch.tick(false).is_none());
        assert!(send.send(one_microphone()).is_ok());
        watch.every = Duration::from_secs(3600);
        assert!(watch.tick(true).is_none(), "old by now");
    }
}
