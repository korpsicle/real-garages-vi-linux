//! Sunshine on the phone. Upstream runs a web page in a hidden browser process and passes its pictures through files;
//! here a thread of the mod runs the same app and draws it itself. Both sides speak upstream's messages (JSON) with
//! `scripts/real_garages_phone.luau`, except that a picture goes to the title as pixels (port/phone.cpp).

pub mod app;
pub mod canvas;
pub mod icons;
pub mod pictures;
pub mod status;
mod text;
pub mod view;
pub mod words;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use app::App;
use canvas::{Canvas, PIXEL_H, PIXEL_W};
use pictures::{Pictures, Vehicles};

/// The one app upstream ships.
const APP: &str = "sunshine";
/// Where the app's own files are, from the mod's folder.
const FILES: &str = "scripts/real_garages_phone/apps/sunshine";
/// Upstream's pace: a new picture every 33 ms at most, and none when nothing changed.
const FRAME: Duration = Duration::from_millis(33);
const TICK: Duration = Duration::from_millis(16);
/// A picture has up to this many columns and rows more than the page, alike its last ones: see `size`.
const SPARE_COLUMNS: u32 = 63;
const SPARE_ROWS: u32 = 127;

/// The width and height of picture `seq`. PengVIn keeps a freed texture while anything still names it, and takes one made
/// later at the same address in the same size for it, old content and all. So a size comes back only after 8192 pictures.
pub fn size(seq: u64) -> (u32, u32) {
    let step = (seq % u64::from((SPARE_COLUMNS + 1) * (SPARE_ROWS + 1))) as u32;
    (
        PIXEL_W + step / (SPARE_ROWS + 1),
        PIXEL_H + step % (SPARE_ROWS + 1),
    )
}

/// The page with the spare columns and rows of picture `seq`.
#[allow(clippy::chunks_exact_to_as_chunks)]
pub fn fill(pixels: &mut Vec<u8>, page: &[u8], seq: u64) {
    let (wide, high) = size(seq);
    pixels.clear();
    pixels.reserve((wide * high * 4) as usize);
    for row in page.chunks_exact((PIXEL_W * 4) as usize) {
        pixels.extend_from_slice(row);
        for _ in PIXEL_W..wide {
            pixels.extend_from_slice(&row[row.len() - 4..]);
        }
    }
    let last_row = pixels.len() - (wide * 4) as usize..pixels.len();
    for _ in PIXEL_H..high {
        pixels.extend_from_within(last_row.clone());
    }
}

/// How the phone reaches the rest of the mod.
#[derive(Clone, Copy)]
pub struct Outside {
    /// Sends a message to the phone script. From any thread.
    pub send: fn(&Value),
    pub log: fn(&str),
    pub vehicles: Vehicles,
}

enum Order {
    /// The number the opened app's pictures carry, and nothing for the app that's closed.
    Open(u64),
    Close,
    Message(Value),
    Stop,
}

struct Frame {
    session: u64,
    seq: u64,
    pixels: Vec<u8>,
}

#[derive(Default)]
struct Shared {
    /// The app that's open, counted up with each opening; 0 while none is.
    session: AtomicU64,
    /// The newest picture nobody has taken yet.
    fresh: Mutex<Option<Frame>>,
    /// The memory of a taken picture, to draw into again.
    spare: Mutex<Vec<u8>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Phone {
    orders: Sender<Order>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    opened: u64,
    /// The picture handed out last: its memory stays until the next one is asked for.
    taken: Option<Frame>,
}

impl Phone {
    /// `folder`: the mod's own.
    pub fn start(folder: PathBuf, outside: Outside) -> std::io::Result<Self> {
        let (orders, inbox) = mpsc::channel();
        let shared = Arc::new(Shared::default());
        let theirs = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("rgvi-phone".to_owned())
            .spawn(move || run(&inbox, &theirs, &folder, outside))?;
        Ok(Self {
            orders,
            shared,
            thread: Some(thread),
            opened: 0,
            taken: None,
        })
    }

    /// A message from the phone script.
    pub fn message(&mut self, json: &str) {
        let Ok(message) = serde_json::from_str::<Value>(json) else {
            return;
        };
        let order = match message["t"].as_str() {
            Some("open") => {
                self.opened += 1;
                // pictures of the app before it are refused from here on
                self.shared.session.store(self.opened, Ordering::Release);
                Order::Open(self.opened)
            }
            Some("close" | "quit") => {
                self.shared.session.store(0, Ordering::Release);
                Order::Close
            }
            _ => Order::Message(message),
        };
        let _ = self.orders.send(order);
    }

    /// The newest picture of the open app, once: its number (always higher than the last one's) and its pixels, as many
    /// as `size` says.
    pub fn frame(&mut self) -> Option<(u64, &[u8])> {
        let fresh = lock(&self.shared.fresh).take()?;
        if fresh.session != self.shared.session.load(Ordering::Acquire) {
            return None;
        }
        if let Some(old) = self.taken.replace(fresh) {
            *lock(&self.shared.spare) = old.pixels;
        }
        self.taken.as_ref().map(|f| (f.seq, f.pixels.as_slice()))
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Open {
    session: u64,
    app: App,
    drawn: Option<Instant>,
}

fn run(inbox: &Receiver<Order>, shared: &Shared, folder: &std::path::Path, outside: Outside) {
    let start = Instant::now();
    let mut canvas: Option<Canvas> = None;
    let mut open: Option<Open> = None;
    let mut seq = 0;
    let mut next_call = 1;
    tell_apps(outside);
    loop {
        // asleep while no app is open
        let first = if open.is_some() {
            match inbox.recv_timeout(TICK) {
                Ok(order) => Some(order),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match inbox.recv() {
                Ok(order) => Some(order),
                Err(_) => return,
            }
        };
        let orders: Vec<Order> = first.into_iter().chain(inbox.try_iter()).collect();
        if orders.iter().any(|o| matches!(o, Order::Stop)) {
            return;
        }
        let done = catch_unwind(AssertUnwindSafe(|| {
            let now = start.elapsed().as_secs_f64();
            for order in orders {
                match order {
                    Order::Open(session) => {
                        close(&mut open, &mut next_call);
                        let canvas = canvas.get_or_insert_with(|| {
                            let files = folder.join(FILES);
                            let marv = std::fs::read(files.join("marv.png")).ok();
                            let canvas = Canvas::new(marv.as_deref());
                            match Pictures::start(files.join("lots"), outside.vehicles) {
                                Ok(pictures) => canvas.with_pictures(pictures),
                                Err(e) => {
                                    (outside.log)(&format!("no thread for the pictures ({e})"));
                                    canvas
                                }
                            }
                        });
                        canvas.opened();
                        open = Some(Open {
                            session,
                            app: App::new(now, next_call, folder.join(FILES)),
                            drawn: None,
                        });
                    }
                    Order::Close => close(&mut open, &mut next_call),
                    Order::Message(m) if m["t"] == "hello" || m["t"] == "apps" => {
                        tell_apps(outside)
                    }
                    Order::Message(m) => {
                        if let (Some(open), Some(canvas)) = (&mut open, &canvas) {
                            open.app.message(now, &m, &canvas.fonts);
                        }
                    }
                    Order::Stop => {}
                }
            }
            let (Some(open), Some(canvas)) = (&mut open, &mut canvas) else {
                return;
            };
            open.app.tick(now, &canvas.fonts);
            for mut message in open.app.take_messages() {
                message["app"] = APP.into();
                (outside.send)(&message);
            }
            for line in open.app.take_logs() {
                (outside.log)(&line);
            }
            if open.drawn.is_none_or(|at| at.elapsed() >= FRAME) && open.app.draw(canvas) {
                open.drawn = Some(Instant::now());
                seq += 1;
                let mut pixels = std::mem::take(&mut *lock(&shared.spare));
                fill(&mut pixels, canvas.pixels(), seq);
                let old = lock(&shared.fresh).replace(Frame {
                    session: open.session,
                    seq,
                    pixels,
                });
                if let Some(old) = old {
                    *lock(&shared.spare) = old.pixels;
                }
            }
        }));
        if done.is_err() {
            // its state can't be trusted: the app closes, and opens afresh
            (outside.log)("the app ran into a mistake of its own and was closed");
            if let Some(o) = open.take() {
                next_call = o.app.next_call();
            }
            canvas = None;
            (outside.send)(&json!({"t": "exit", "app": APP, "why": "a mistake in the app"}));
        }
    }
}

fn close(open: &mut Option<Open>, next_call: &mut u64) {
    if let Some(o) = open.take() {
        *next_call = o.app.next_call();
    }
}

fn tell_apps(outside: Outside) {
    // the icon is the picture's name in VISE's script folder, where the mod's own is copied
    let icon = "real_garages_phone/apps/sunshine/icon.png";
    (outside.send)(&json!({"t": "apps", "list": [{"id": APP, "label": "Sunshine", "icon": icon}]}));
}
