//! Computes clip effects for the viewer on a background thread, so the UI
//! never waits for them. Until a result is ready the viewer shows the last
//! result of the same clip (or the plain frame); during playback the next
//! frame is prepared ahead.

use parking_lot::Mutex;
use splice_fx::Recipe;
use splice_media::VideoFrame;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

const KEEP: usize = 40;

struct Job {
    key: u64,
    slot: String,
    frame: Arc<VideoFrame>,
    recipe: Recipe,
    ahead: bool,
}

#[derive(Default)]
struct Shared {
    done: HashMap<u64, (Arc<VideoFrame>, u64)>,
    queued: HashSet<u64>,
    last: HashMap<String, Arc<VideoFrame>>,
    tick: u64,
}

pub struct FxWorker {
    tx: Sender<Job>,
    shared: Arc<Mutex<Shared>>,
}

impl FxWorker {
    /// `wake` runs after each finished frame (the frontend redraws).
    pub fn new(wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let s = shared.clone();
        let _ = std::thread::Builder::new().name("splice-fx".into()).spawn(move || run(rx, s, wake));
        Self { tx, shared }
    }

    /// The processed frame for `key` (true), else the newest result of
    /// `slot` (false; None: show the plain frame). Queues the work.
    pub fn get(&self, slot: &str, key: u64, frame: &Arc<VideoFrame>, recipe: Recipe) -> (Option<Arc<VideoFrame>>, bool) {
        let mut g = self.shared.lock();
        g.tick += 1;
        let tick = g.tick;
        if let Some((f, used)) = g.done.get_mut(&key) {
            *used = tick;
            let f = f.clone();
            g.last.insert(slot.to_string(), f.clone());
            return (Some(f), true);
        }
        if g.queued.insert(key) {
            let _ = self.tx.send(Job { key, slot: slot.to_string(), frame: frame.clone(), recipe, ahead: false });
        }
        (g.last.get(slot).cloned(), false)
    }

    /// Prepares a frame that will be needed soon (playback).
    pub fn ahead(&self, key: u64, frame: &Arc<VideoFrame>, recipe: Recipe) {
        let mut g = self.shared.lock();
        if !g.done.contains_key(&key) && g.queued.insert(key) {
            let _ = self.tx.send(Job { key, slot: String::new(), frame: frame.clone(), recipe, ahead: true });
        }
    }
}

fn run(rx: Receiver<Job>, shared: Arc<Mutex<Shared>>, wake: impl Fn()) {
    while let Ok(first) = rx.recv() {
        let mut jobs = vec![first];
        jobs.extend(rx.try_iter());
        // Only the newest request of each slot matters; prepared-ahead
        // frames come after the ones on screen.
        let mut newest: HashMap<String, usize> = HashMap::new();
        for (i, j) in jobs.iter().enumerate() {
            if !j.ahead {
                newest.insert(j.slot.clone(), i);
            }
        }
        let (mut now, mut later, mut dropped) = (Vec::new(), Vec::new(), Vec::new());
        for (i, j) in jobs.into_iter().enumerate() {
            match (j.ahead, newest.get(&j.slot) == Some(&i)) {
                (false, true) => now.push(j),
                (true, _) if later.len() < 4 => later.push(j),
                _ => dropped.push(j.key),
            }
        }
        {
            let mut g = shared.lock();
            dropped.iter().for_each(|k| {
                g.queued.remove(k);
            });
        }
        for j in now.into_iter().chain(later) {
            let f = &j.frame;
            let rgba = splice_fx::apply(&f.rgba, f.width as usize, f.height as usize, &j.recipe);
            let out = Arc::new(VideoFrame { width: f.width, height: f.height, rgba: Arc::new(rgba) });
            let mut g = shared.lock();
            g.queued.remove(&j.key);
            g.tick += 1;
            let tick = g.tick;
            g.done.insert(j.key, (out, tick));
            if g.done.len() > KEEP {
                if let Some(old) = g.done.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| *k) {
                    g.done.remove(&old);
                }
            }
            drop(g);
            wake();
        }
    }
}
