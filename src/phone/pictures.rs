//! The pictures the app doesn't draw itself: the lots' (upstream's, beside the app) and the vehicles' (the title's own,
//! from the player's copy: port/pictures.cpp). A thread reads each the first time it comes into view and makes it the size
//! it's shown at. Until then, and where there's none, what's drawn under it shows.

use std::collections::HashMap;
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

use tiny_skia::{IntSize, Pixmap};

/// Pictures not shown for the longest are let go above this.
const ROOM: usize = 48 << 20;
/// Of a side; a picture may unpack to one of this size.
const LARGEST: u32 = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Picture {
    /// By its id.
    Lot(Arc<str>),
    /// By its model.
    Vehicle(Arc<str>),
    /// The same in a small box: closer, as there's much empty floor around it.
    SmallVehicle(Arc<str>),
}

/// Red, green, blue and one more byte for each pixel, row by row.
pub struct Pixels {
    pub wide: u32,
    pub high: u32,
    pub data: Vec<u8>,
}

/// The title's picture of a model, or a custom vehicle's from its maker. Asked on the pictures' own thread.
pub type Vehicles = fn(&str) -> Option<Pixels>;

/// A picture and its size in pixels.
type Wanted = (Picture, u32, u32);

enum Slot {
    /// Asked for, or there's none.
    Nothing,
    Here {
        picture: Pixmap,
        shown: u64,
    },
}

pub struct Pictures {
    slots: HashMap<Wanted, Slot>,
    asking: Option<Sender<Wanted>>,
    answers: Receiver<(Wanted, Pixmap)>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// How often the app was drawn.
    drawn: u64,
}

impl Pictures {
    /// `lots`: the folder with the lots' pictures.
    pub fn start(lots: PathBuf, vehicles: Vehicles) -> io::Result<Self> {
        let (asking, asked) = mpsc::channel::<Wanted>();
        let (answer, answers) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let theirs = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("rgvi-pictures".to_owned())
            .spawn(move || {
                for wanted in asked {
                    if theirs.load(Ordering::Relaxed) {
                        return;
                    }
                    let made = catch_unwind(AssertUnwindSafe(|| make(&wanted, &lots, vehicles)));
                    if let Ok(Some(picture)) = made
                        && answer.send((wanted, picture)).is_err()
                    {
                        return;
                    }
                }
            })?;
        Ok(Self {
            slots: HashMap::new(),
            asking: Some(asking),
            answers,
            stop,
            thread: Some(thread),
            drawn: 0,
        })
    }

    /// Takes in the pictures made since the last time. Were there any?
    pub fn arrived(&mut self) -> bool {
        let mut any = false;
        for (wanted, picture) in self.answers.try_iter() {
            let shown = self.drawn;
            self.slots.insert(wanted, Slot::Here { picture, shown });
            any = true;
        }
        if any {
            self.make_room(ROOM);
        }
        any
    }

    /// Those that didn't come are asked for once more: the app was opened again.
    pub fn ask_again(&mut self) {
        self.slots
            .retain(|_, slot| matches!(slot, Slot::Here { .. }));
    }

    /// Before the app is drawn anew.
    pub fn next(&mut self) {
        self.drawn += 1;
    }

    /// The picture, if it's here; if not it's on its way from now on.
    pub fn get(&mut self, picture: &Picture, wide: u32, high: u32) -> Option<&Pixmap> {
        let wanted = (picture.clone(), wide, high);
        let slot = self.slots.entry(wanted).or_insert_with_key(|wanted| {
            if let Some(asking) = &self.asking {
                let _ = asking.send(wanted.clone());
            }
            Slot::Nothing
        });
        match slot {
            Slot::Nothing => None,
            Slot::Here { picture, shown } => {
                *shown = self.drawn;
                Some(picture)
            }
        }
    }

    /// Lets go of those not shown for the longest, never of one that's on the screen.
    fn make_room(&mut self, room: usize) {
        let mut all: Vec<(u64, usize, Wanted)> = Vec::new();
        for (wanted, slot) in &self.slots {
            if let Slot::Here { picture, shown } = slot {
                all.push((*shown, picture.data().len(), wanted.clone()));
            }
        }
        let mut total: usize = all.iter().map(|(_, bytes, _)| bytes).sum();
        all.sort_by_key(|(shown, ..)| *shown);
        for (shown, bytes, wanted) in all {
            if total <= room || shown >= self.drawn {
                return;
            }
            self.slots.remove(&wanted);
            total -= bytes;
        }
    }
}

impl Drop for Pictures {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.asking = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// An id or a model and nothing else: it becomes a file's name.
fn plain(name: &str) -> bool {
    (1..=47).contains(&name.len()) // custom_ and a model of 40
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn make((picture, wide, high): &Wanted, lots: &Path, vehicles: Vehicles) -> Option<Pixmap> {
    let (Picture::Lot(name) | Picture::Vehicle(name) | Picture::SmallVehicle(name)) = picture;
    if !plain(name) {
        return None;
    }
    let (pixels, closer) = match picture {
        Picture::Lot(id) => (
            jpeg(&std::fs::read(lots.join(format!("{id}.jpg"))).ok()?)?,
            1.0,
        ),
        Picture::Vehicle(model) => (vehicles(model)?, 1.0),
        Picture::SmallVehicle(model) => (vehicles(model)?, 1.35),
    };
    cover(&pixels, *wide, *high, closer)
}

/// Three colours or only greys, 8 bits each: what upstream ships, and what the maker of a custom vehicle may have put beside its file.
pub fn jpeg(file: &[u8]) -> Option<Pixels> {
    let mut decoder = jpeg_decoder::Decoder::new(file);
    decoder.set_max_decoding_buffer_size((LARGEST * LARGEST * 3) as usize);
    let rgb = decoder.decode().ok()?;
    let info = decoder.info()?;
    let data = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => {
            let pixels = rgb.as_chunks::<3>().0.iter();
            pixels.flat_map(|&[r, g, b]| [r, g, b, 255]).collect()
        }
        jpeg_decoder::PixelFormat::L8 => rgb.iter().flat_map(|&l| [l, l, l, 255]).collect(),
        _ => return None,
    };
    Some(Pixels {
        wide: u32::from(info.width),
        high: u32::from(info.height),
        data,
    })
}

/// How much of which source pixels goes into each of `size` pixels: `span` source pixels around the middle of `all`.
fn shares(size: u32, all: u32, span: f32) -> Vec<Vec<(usize, f32)>> {
    let step = span / size as f32;
    let from = (all as f32 - span) / 2.0;
    let half = step.max(1.0) / 2.0;
    (0..size)
        .map(|i| {
            let middle = from + (i as f32 + 0.5) * step;
            let (low, high) = (middle - half, middle + half);
            (low.floor() as i64..high.ceil() as i64)
                .map(|p| {
                    let share = (high.min(p as f32 + 1.0) - low.max(p as f32)).max(0.0);
                    let at = p.clamp(0, i64::from(all) - 1) as usize;
                    (at, share / (half * 2.0))
                })
                .collect()
        })
        .collect()
}

/// The middle of a picture, as much as fills `wide` x `high`, `closer` times nearer than it needs to be. Opaque.
fn cover(from: &Pixels, wide: u32, high: u32, closer: f32) -> Option<Pixmap> {
    let sides = [from.wide, from.high, wide, high];
    let bytes = from.wide as usize * from.high as usize * 4;
    if sides.iter().any(|s| !(1..=LARGEST).contains(s)) || from.data.len() != bytes {
        return None;
    }
    let scale = (wide as f32 / from.wide as f32).max(high as f32 / from.high as f32) * closer;
    let columns = shares(wide, from.wide, wide as f32 / scale);
    let rows = shares(high, from.high, high as f32 / scale);
    // first across, then down
    let mut across = vec![[0.0f32; 3]; wide as usize * from.high as usize];
    let lines = from.data.chunks(from.wide as usize * 4);
    for (line, out) in lines.zip(across.chunks_mut(wide as usize)) {
        for (column, out) in columns.iter().zip(out) {
            for &(at, share) in column {
                for (c, sum) in out.iter_mut().enumerate() {
                    *sum += f32::from(line[at * 4 + c]) * share;
                }
            }
        }
    }
    let mut data = Vec::with_capacity(wide as usize * high as usize * 4);
    for row in &rows {
        for x in 0..wide as usize {
            let mut sums = [0.0f32; 3];
            for &(at, share) in row {
                for (sum, value) in sums.iter_mut().zip(across[at * wide as usize + x]) {
                    *sum += value * share;
                }
            }
            data.extend(sums.map(|sum| sum.round().clamp(0.0, 255.0) as u8));
            data.push(255);
        }
    }
    Pixmap::from_vec(data, IntSize::from_wh(wide, high)?)
}

/// A file under `folder` by its names in lower case, however they're spelled there: the title doesn't mind capitals,
/// Linux does.
pub fn find(folder: &Path, names: &[&str]) -> Option<PathBuf> {
    let mut at = folder.to_owned();
    for name in names {
        let exact = at.join(name);
        at = if exact.exists() {
            exact
        } else {
            std::fs::read_dir(&at)
                .ok()?
                .flatten()
                .find(|e| e.file_name().eq_ignore_ascii_case(name))?
                .path()
        };
    }
    at.is_file().then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red on the left half, blue on the right.
    fn halves(wide: u32, high: u32) -> Pixels {
        let row = (0..wide).flat_map(|x| {
            if x < wide / 2 {
                [255, 0, 0, 0]
            } else {
                [0, 0, 255, 0]
            }
        });
        let row: Vec<u8> = row.collect();
        Pixels {
            wide,
            high,
            data: row.repeat(high as usize),
        }
    }

    #[test]
    fn a_picture_fills_its_box() {
        for (wide, high) in [(148, 92), (626, 300), (16, 400), (7, 3)] {
            for closer in [1.0, 1.35] {
                let made = cover(&halves(64, 36), wide, high, closer).unwrap();
                assert_eq!((made.width(), made.height()), (wide, high));
                let data = made.data();
                assert_eq!(data[..4], [255, 0, 0, 255]);
                assert_eq!(data[data.len() - 4..], [0, 0, 255, 255]);
            }
        }
    }

    #[test]
    fn what_makes_no_sense_is_no_picture() {
        let mut short = halves(8, 8);
        short.data.pop();
        assert!(cover(&short, 10, 10, 1.0).is_none());
        assert!(cover(&halves(8, 8), 0, 10, 1.0).is_none());
        assert!(jpeg(b"not a picture").is_none());
        for name in ["", "../marv", "Banshee", "a.b", &"a".repeat(48)] {
            assert!(!plain(name), "{name}");
        }
        assert!(plain("216c_streamer"));
        assert!(plain(&format!("custom_{}", "a-".repeat(20))));
    }

    #[test]
    fn the_oldest_are_let_go() {
        let vehicles: Vehicles = |_| Some(halves(4, 4));
        let mut p = Pictures::start(PathBuf::new(), vehicles).unwrap();
        for name in ["a", "b"] {
            p.next();
            let picture = Picture::Vehicle(name.into());
            while p.get(&picture, 10, 10).is_none() {
                std::thread::yield_now();
                p.arrived();
            }
        }
        p.make_room(400);
        let left: Vec<&Wanted> = p.slots.keys().collect();
        assert_eq!(left, [&(Picture::Vehicle("b".into()), 10, 10)]);
        // on the screen: it stays
        p.make_room(0);
        assert_eq!(p.slots.len(), 1);
    }

    #[test]
    fn a_picture_that_failed_is_asked_for_again() {
        static ASKED: AtomicBool = AtomicBool::new(false);
        // fails the first time
        let vehicles: Vehicles = |_| ASKED.swap(true, Ordering::Relaxed).then(|| halves(4, 4));
        let mut p = Pictures::start(PathBuf::new(), vehicles).unwrap();
        let picture = Picture::Vehicle("a".into());
        assert!(p.get(&picture, 10, 10).is_none());
        while !ASKED.load(Ordering::Relaxed) {
            std::thread::yield_now();
        }
        p.ask_again();
        assert!(p.get(&picture, 10, 10).is_none());
        while !p.arrived() {
            std::thread::yield_now();
        }
        // one that's here stays
        p.ask_again();
        assert!(p.get(&picture, 10, 10).is_some());
    }

    #[test]
    fn a_file_is_found_in_any_spelling() {
        let folder = std::env::temp_dir().join(format!("rgvi-find-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("Data/UI")).unwrap();
        std::fs::write(folder.join("Data/UI/Store.ttpf"), "x").unwrap();
        assert!(find(&folder, &["data", "ui", "store.ttpf"]).is_some());
        assert!(find(&folder, &["data", "ui"]).is_none());
        assert!(find(&folder, &["data", "other"]).is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
