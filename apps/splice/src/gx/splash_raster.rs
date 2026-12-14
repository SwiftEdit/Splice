//! Worker thread that renders splash frames (tunnel + atmosphere) on the
//! CPU, so the UI thread only uploads finished pictures.

use splice_ui::tunnel::{atmosphere::Layer, raster, Shape};
use std::sync::{Arc, Condvar, Mutex};

/// A finished frame: width, height, RGBA.
pub type Frame = (u32, u32, Vec<u8>);

#[derive(Default)]
struct Shared {
    /// Newest request (older ones are skipped).
    request: Option<(Vec<Shape>, u32, u32)>,
    frame: Option<Frame>,
    stop: bool,
}

pub struct Raster {
    shared: Arc<(Mutex<Shared>, Condvar)>,
}

impl Raster {
    pub fn new(atmosphere: Arc<Layer>) -> Self {
        let shared: Arc<(Mutex<Shared>, Condvar)> = Arc::default();
        let worker = shared.clone();
        std::thread::Builder::new()
            .name("splash-raster".into())
            .spawn(move || {
                let atmo = raster::atmosphere_pixmap(&atmosphere);
                let (lock, cv) = &*worker;
                loop {
                    let (shapes, w, h) = {
                        let mut g = lock.lock().unwrap();
                        while g.request.is_none() && !g.stop {
                            g = cv.wait(g).unwrap();
                        }
                        if g.stop {
                            return;
                        }
                        g.request.take().unwrap()
                    };
                    if let Some(px) = raster::render(&shapes, atmo.as_ref(), w, h) {
                        lock.lock().unwrap().frame = Some((w, h, px));
                    }
                }
            })
            .ok();
        Self { shared }
    }

    /// Asks for a frame of `shapes` at `w` × `h` pixels.
    pub fn request(&self, shapes: Vec<Shape>, w: u32, h: u32) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().request = Some((shapes, w, h));
        cv.notify_one();
    }

    /// The newest finished frame, if one came in since the last call.
    pub fn take(&self) -> Option<Frame> {
        self.shared.0.lock().unwrap().frame.take()
    }
}

impl Drop for Raster {
    fn drop(&mut self) {
        let (lock, cv) = &*self.shared;
        lock.lock().unwrap().stop = true;
        cv.notify_one();
    }
}
