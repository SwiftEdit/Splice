use crate::cache::FrameKey;
use crate::engine::Shared;
use crate::planner::Plan;
use splice_core::MediaId;
use splice_media::VideoReader;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Largest forward jump served by reading on instead of re-seeking.
const MAX_SKIP: i64 = 36;
/// Frames decoded in one go once a reader is warm.
const BURST: usize = 12;
const MAX_READERS: usize = 6;

/// One decode worker. Media files are sharded across workers so every
/// sequential reader is owned by exactly one thread.
pub struct Worker {
    index: usize,
    count: usize,
    shared: Arc<Shared>,
    readers: HashMap<MediaId, (VideoReader, Instant)>,
    dead: HashSet<FrameKey>,
    failed: HashMap<MediaId, Instant>,
}

impl Worker {
    pub fn spawn(index: usize, count: usize, shared: Arc<Shared>) -> std::thread::JoinHandle<()> {
        std::thread::Builder::new()
            .name(format!("splice-decode-{index}"))
            .spawn(move || {
                let w = Worker { index, count, shared, readers: HashMap::new(), dead: HashSet::new(), failed: HashMap::new() };
                w.run()
            })
            .expect("spawn decode worker")
    }

    fn mine(&self, m: MediaId) -> bool {
        (m.0 as usize) % self.count == self.index
    }

    fn run(mut self) {
        while !self.shared.is_shutdown() {
            let plan = self.shared.plan();
            let next = plan.keys.iter().copied().find(|k| {
                self.mine(k.0) && !self.dead.contains(k) && !self.is_failed(k.0) && !self.shared.cache.contains(k)
            });
            match next {
                Some(key) => self.decode(key, &plan),
                None => self.shared.wait_for_work(Duration::from_millis(15)),
            }
            if self.dead.len() > 20_000 {
                self.dead.clear();
            }
        }
    }

    fn is_failed(&self, m: MediaId) -> bool {
        self.failed.get(&m).is_some_and(|t| t.elapsed() < Duration::from_secs(5))
    }

    fn decode(&mut self, key: FrameKey, plan: &Plan) {
        let (media, frame) = key;
        let Some(entry) = self.shared.media.load().get(&media).cloned() else { return };
        let reusable = self.readers.get(&media).is_some_and(|(r, _)| {
            !r.is_finished() && r.position <= frame && frame - r.position <= MAX_SKIP && !entry.is_still()
        });
        if !reusable {
            self.readers.remove(&media);
            match VideoReader::open(&entry.info.path, frame, entry.fps(), entry.proxy, entry.is_still()) {
                Ok(r) => {
                    self.trim_readers();
                    self.readers.insert(media, (r, Instant::now()));
                }
                Err(e) => {
                    log::warn!("cannot open {:?}: {e}", entry.info.path);
                    self.failed.insert(media, Instant::now());
                    return;
                }
            }
        }
        let wanted = |k: &FrameKey| plan.set.contains(k);
        let (reader, used) = self.readers.get_mut(&media).expect("reader present");
        *used = Instant::now();
        let mut produced = 0;
        loop {
            let pos = reader.position;
            let Some(f) = reader.next() else {
                self.dead.insert((media, frame.max(pos)));
                break;
            };
            let k = (media, pos);
            if pos >= frame || plan.set.contains(&k) {
                self.shared.cache.insert(k, Arc::new(f), &wanted);
                if pos >= frame {
                    produced += 1;
                }
            }
            let next = (media, reader.position);
            let keep_going = produced < BURST && plan.set.contains(&next) && !self.shared.cache.contains(&next);
            if pos >= frame && !keep_going {
                break;
            }
            if self.shared.is_shutdown() {
                break;
            }
        }
        self.shared.notify_frame();
    }

    fn trim_readers(&mut self) {
        while self.readers.len() >= MAX_READERS {
            let oldest = self.readers.iter().min_by_key(|(_, (_, t))| *t).map(|(m, _)| *m);
            match oldest {
                Some(m) => self.readers.remove(&m),
                None => break,
            };
        }
    }
}
