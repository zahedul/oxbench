//! Where saved clips live, reached from a background thread so a keychain permission prompt
//! never freezes the window.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use eframe::egui;
use serde::{Deserialize, Serialize};

#[cfg(not(test))]
pub use super::keychain::open_system_vault;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub id: String,
    pub label: String,
    pub text: String,
    pub is_secret: bool,
    /// Seconds since the Unix epoch.
    pub saved_at: i64,
}

pub trait ClipVault: Send {
    fn load(&mut self) -> Result<Vec<Clip>, String>;
    /// Adds the clip, or replaces the one with its id.
    fn put(&mut self, clip: &Clip) -> Result<(), String>;
    fn delete(&mut self, id: &str) -> Result<(), String>;
    /// A problem worth showing that didn't stop loading, taken once.
    fn take_warning(&mut self) -> Option<String> {
        None
    }
}

/// Keeps clips for the life of the process, for tests. Clones share one list, so a test
/// can read what the worker thread stored.
#[cfg(test)]
#[derive(Clone, Default)]
pub struct MemoryVault {
    pub clips: std::sync::Arc<std::sync::Mutex<Vec<Clip>>>,
}

#[cfg(test)]
impl MemoryVault {
    pub fn stored(&self) -> Vec<Clip> {
        self.clips
            .lock()
            .map_or_else(|_| Vec::new(), |clips| clips.clone())
    }

    fn with_clips<T>(&self, change: impl FnOnce(&mut Vec<Clip>) -> T) -> Result<T, String> {
        let mut clips = self
            .clips
            .lock()
            .map_err(|_| "The test vault was poisoned.".to_owned())?;
        Ok(change(&mut clips))
    }
}

#[cfg(test)]
impl ClipVault for MemoryVault {
    fn load(&mut self) -> Result<Vec<Clip>, String> {
        self.with_clips(|clips| clips.clone())
    }

    fn put(&mut self, clip: &Clip) -> Result<(), String> {
        self.with_clips(
            |clips| match clips.iter_mut().find(|saved| saved.id == clip.id) {
                Some(saved) => clip.clone_into(saved),
                None => clips.push(clip.clone()),
            },
        )
    }

    fn delete(&mut self, id: &str) -> Result<(), String> {
        self.with_clips(|clips| clips.retain(|saved| saved.id != id))
    }
}

enum Request {
    Load,
    Put(Clip),
    Delete(String),
}

pub enum Reply {
    Loaded(Result<Vec<Clip>, String>),
    Failed(String),
}

/// A vault running on its own thread. Requests are handled in the order they were sent.
pub struct VaultWorker {
    requests: Sender<Request>,
    replies: Receiver<Reply>,
}

impl VaultWorker {
    /// Starts the thread and asks it to load. Fails only when no thread can be started.
    pub fn start(ctx: &egui::Context, mut vault: Box<dyn ClipVault>) -> Result<Self, String> {
        let (requests, request_receiver) = mpsc::channel::<Request>();
        let (reply_sender, replies) = mpsc::channel();
        let ctx = ctx.clone();
        thread::Builder::new()
            .name("oxbench-saved-clips".to_owned())
            .spawn(move || {
                for request in request_receiver {
                    let reply = match request {
                        Request::Load => {
                            let loaded = Reply::Loaded(vault.load());
                            let warning = vault.take_warning().map(Reply::Failed);
                            if reply_sender.send(loaded).is_err() {
                                return;
                            }
                            warning
                        }
                        Request::Put(clip) => vault.put(&clip).err().map(Reply::Failed),
                        Request::Delete(id) => vault.delete(&id).err().map(Reply::Failed),
                    };
                    let Some(reply) = reply else {
                        continue;
                    };
                    // Sending fails only once the tool is gone, when nobody needs the reply.
                    if reply_sender.send(reply).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            })
            .map_err(|error| format!("Saved clips couldn't start: {error}"))?;
        let worker = Self { requests, replies };
        worker.send(Request::Load);
        Ok(worker)
    }

    pub fn put(&self, clip: Clip) {
        self.send(Request::Put(clip));
    }

    pub fn delete(&self, id: String) {
        self.send(Request::Delete(id));
    }

    pub fn take_replies(&self) -> Vec<Reply> {
        self.replies.try_iter().collect()
    }

    /// The thread stops only when this worker is dropped, so sending can't fail before then.
    fn send(&self, request: Request) {
        let _ = self.requests.send(request);
    }
}
