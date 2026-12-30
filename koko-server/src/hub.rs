use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tokio::sync::mpsc;

pub const MAX_CONNS_PER_USER: usize = 5;
pub const MAX_CONNS_TOTAL: usize = 2000;

/// Live sockets per user. Frames are pre-encoded MessagePack shared by all recipients.
#[derive(Default)]
pub struct Hub {
    // (connection id, can decode `File` frames, sender)
    conns: Mutex<HashMap<i64, Vec<(u64, bool, mpsc::Sender<std::sync::Arc<Vec<u8>>>)>>>,
    next: AtomicU64,
}

impl Hub {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Vec<(u64, bool, mpsc::Sender<std::sync::Arc<Vec<u8>>>)>>> {
        self.conns.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Returns None when the server is full. The oldest socket of a user is dropped past the per-user cap.
    pub fn register(&self, uid: i64) -> Option<(u64, mpsc::Receiver<std::sync::Arc<Vec<u8>>>)> {
        let mut m = self.lock();
        if m.values().map(|v| v.len()).sum::<usize>() >= MAX_CONNS_TOTAL {
            return None;
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel(256);
        let v = m.entry(uid).or_default();
        if v.len() >= MAX_CONNS_PER_USER {
            v.remove(0);
        }
        v.push((id, false, tx));
        Some((id, rx))
    }

    /// True when this was the user's last socket.
    pub fn unregister(&self, uid: i64, id: u64) -> bool {
        let mut m = self.lock();
        if let Some(v) = m.get_mut(&uid) {
            v.retain(|(i, _, _)| *i != id);
            if v.is_empty() {
                m.remove(&uid);
                return true;
            }
        }
        false
    }

    /// This connection said it can decode `File` frames. Older clients never say it, so they never receive a
    /// frame they cannot decode - the socket codec is positional msgpack, and an unknown variant is a decode error
    /// that would drop the connection.
    pub fn set_files(&self, uid: i64, id: u64) {
        let mut m = self.lock();
        if let Some(v) = m.get_mut(&uid) {
            for (i, files, _) in v.iter_mut() {
                if *i == id {
                    *files = true;
                }
            }
        }
    }

    /// Send to the sockets of `users` that declared `Caps { files: true }`. A connection that did not is skipped
    /// rather than sent a frame it cannot decode.
    pub fn send_files(&self, users: &[i64], frame: Vec<u8>, skip: Option<u64>) {
        let frame = std::sync::Arc::new(frame);
        let mut m = self.lock();
        for u in users {
            if let Some(v) = m.get_mut(u) {
                v.retain(|(id, files, tx)| {
                    if Some(*id) == skip || !*files {
                        return true;
                    }
                    tx.try_send(frame.clone()).is_ok()
                });
            }
        }
    }

    /// The subset of `users` with at least one live socket.
    pub fn online_of(&self, users: &[i64]) -> Vec<i64> {
        let m = self.lock();
        users.iter().copied().filter(|u| m.contains_key(u)).collect()
    }

    /// Close every live socket of `uid` and return how many there were. Dropping a socket's sender ends that
    /// socket's outbound loop, which ends the connection: this is what makes a revoked session reach a client that
    /// is already connected, instead of waiting for it to reconnect on its own.
    pub fn close_user(&self, uid: i64) -> usize {
        let mut m = self.lock();
        m.remove(&uid).map(|v| v.len()).unwrap_or(0)
    }

    /// True when the user has at least one live socket. The push path checks this.
    pub fn is_online(&self, uid: i64) -> bool {
        self.lock().contains_key(&uid)
    }

    /// Send to every socket of `users` except `skip`. A full queue means a stuck client: drop it so it resumes later.
    pub fn send(&self, users: &[i64], frame: Vec<u8>, skip: Option<u64>) {
        let frame = std::sync::Arc::new(frame);
        let mut m = self.lock();
        for u in users {
            if let Some(v) = m.get_mut(u) {
                v.retain(|(id, _, tx)| Some(*id) == skip || tx.try_send(frame.clone()).is_ok());
            }
        }
    }
}
