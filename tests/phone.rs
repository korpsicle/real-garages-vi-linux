//! The phone's thread: opening, pictures, messages both ways and closing.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use real_garages_vi::phone::canvas::{PIXEL_H, PIXEL_W};
use real_garages_vi::phone::{Outside, Phone, fill, size};
use serde_json::{Value, json};

static SENT: Mutex<Vec<Value>> = Mutex::new(Vec::new());

/// Waits for a message of the app that `wanted` takes.
fn sent(wanted: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        let mut all = SENT.lock().unwrap();
        if let Some(at) = all.iter().position(&wanted) {
            return all.remove(at);
        }
        drop(all);
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("nothing like it in {:?}", SENT.lock().unwrap());
}

fn picture(phone: &mut Phone) -> (u64, Vec<u8>) {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if let Some((seq, pixels)) = phone.frame() {
            return (seq, pixels.to_vec());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("no picture");
}

// one test: what the app sends goes to one place
#[test]
fn opens_draws_answers_and_closes() {
    let outside = Outside {
        send: |m| SENT.lock().unwrap().push(m.clone()),
        log: |line| panic!("the app says: {line}"),
        vehicles: |_| None,
    };
    let mut phone = Phone::start(PathBuf::from(env!("CARGO_MANIFEST_DIR")), outside).unwrap();
    let apps = sent(|m| m["t"] == "apps");
    assert_eq!(apps["list"][0]["id"], "sunshine");
    let icon = apps["list"][0]["icon"].as_str().unwrap();
    assert!(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("scripts")
            .join(icon)
            .is_file()
    );
    phone.message(r#"{"t":"hello"}"#);
    sent(|m| m["t"] == "apps");
    assert!(phone.frame().is_none(), "nothing is open");

    phone.message("not JSON");
    phone.message(r#"{"t":"open","app":"sunshine"}"#);
    let (first, pixels) = picture(&mut phone);
    let (wide, high) = size(first);
    let row = (wide * 4) as usize;
    assert_eq!(pixels.len(), row * high as usize);
    let last = (PIXEL_H - 1) as usize * row;
    assert_eq!(
        pixels[last..last + row],
        pixels[pixels.len() - row..],
        "the spare rows are like the last one"
    );
    let status = sent(|m| m["fn"] == "ssr.status");
    assert_eq!(
        (status["t"].as_str(), status["app"].as_str()),
        (Some("call"), Some("sunshine"))
    );
    let closed = json!({"t": "reply", "id": status["id"], "ok": true, "v": {"open": false, "why": "Not now."}});
    phone.message(&closed.to_string());
    let (second, _) = picture(&mut phone);
    assert!(second > first);

    phone.message(r#"{"t":"pad","b":"b"}"#);
    assert_eq!(sent(|m| m["t"] == "exit")["app"], "sunshine");
    phone.message(r#"{"t":"close"}"#);
    assert!(phone.frame().is_none());

    // opened again: the numbers go on, also those of its calls
    phone.message(r#"{"t":"open","app":"sunshine"}"#);
    let (third, _) = picture(&mut phone);
    assert!(third > second);
    assert!(sent(|m| m["fn"] == "ssr.status")["id"].as_u64() > status["id"].as_u64());
    drop(phone);
}

#[test]
fn a_size_comes_back_only_after_thousands_of_pictures() {
    let sizes: std::collections::HashSet<_> = (1000..1000 + 8192).map(size).collect();
    assert_eq!(sizes.len(), 8192);
    assert!(sizes.iter().all(|&(w, h)| w >= PIXEL_W && h >= PIXEL_H));
}

#[test]
fn spare_columns_and_rows_are_like_the_last_ones() {
    let page: Vec<u8> = (0..PIXEL_W * PIXEL_H)
        .flat_map(|i| [(i % PIXEL_W) as u8, (i / PIXEL_W) as u8, 3, 255])
        .collect();
    let mut pixels = vec![9; 5];
    let seq = 40 * 128 + 5;
    fill(&mut pixels, &page, seq);
    let (wide, high) = size(seq);
    assert_eq!((wide, high), (PIXEL_W + 40, PIXEL_H + 5));
    assert_eq!(pixels.len(), (wide * high * 4) as usize);
    for y in 0..high {
        for x in 0..wide {
            let at = ((y * wide + x) * 4) as usize;
            let from = ((y.min(PIXEL_H - 1) * PIXEL_W + x.min(PIXEL_W - 1)) * 4) as usize;
            assert_eq!(pixels[at..at + 4], page[from..from + 4], "{x}, {y}");
        }
    }
}
