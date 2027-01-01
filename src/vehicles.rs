//! Custom vehicles: the files their makers write (upstream's custom-vehicles/README.md), read for the scripts. What counts is
//! decided there (lib/real_garages_customs); here the lines go as they are, with word of a picture beside the file.
//! Upstream reads one folder. Here it's the player's own in the mod's data, which an update leaves alone, and then that of
//! every installed mod, so a download made for Windows works as it is.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

/// The player's own files, in the mod's data.
pub const OWN: &str = "vehicles";
/// Where a vehicle's download has them, in its mod's folder.
const THEIRS: &str = "plugins/real-garages-vi/vehicles";
const KEYS: [&str; 7] = [
    "model",
    "name",
    "category",
    "price",
    "register",
    "trunk_loadout",
    "trunk_loot_visible",
];
const MODEL: usize = 0;
const NAME: usize = 1;
const MOST_FILES: usize = 300;
const MOST_INI: u64 = 64 << 10;
const MOST_PICTURE: u64 = 4 << 20;
/// Of one event, which VISE takes up to 32 KiB and 512 values of.
const MOST_LISTED: usize = 40;
const MOST_BYTES: usize = 24 << 10;

#[derive(Default)]
pub struct Found {
    /// The payloads of `rgvi.vehicles`, one at least.
    pub events: Vec<String>,
    /// The pictures, by the name the scripts give them.
    pub pictures: HashMap<String, PathBuf>,
    /// There are more files than are read.
    pub too_many: bool,
}

/// `data`: the mod's own data; `mods`: the folder all mods are in.
pub fn read(data: Option<&Path>, mods: Option<&Path>) -> Found {
    let mut folders: Vec<PathBuf> = data.map(|data| data.join(OWN)).into_iter().collect();
    if let Some(mods) = mods {
        let all = entries(mods).into_iter();
        folders.extend(all.map(|(_, path)| path.join(THEIRS)));
    }
    let mut found = Found::default();
    let mut seen = HashSet::new();
    let (mut lists, mut list, mut bytes, mut files) = (Vec::new(), Vec::new(), 0, 0);
    for folder in folders {
        let all = entries(&folder);
        for (name, path) in &all {
            if !ends_with(name, ".ini") || !path.is_file() {
                continue;
            }
            files += 1;
            if files > MOST_FILES {
                found.too_many = true;
                break;
            }
            let one = vehicle(name, path, &all, &mut seen, &mut found.pictures);
            let size = one.to_string().len() + 1;
            if list.len() == MOST_LISTED || (!list.is_empty() && bytes + size > MOST_BYTES) {
                lists.push(std::mem::take(&mut list));
                bytes = 0;
            }
            bytes += size;
            list.push(one);
        }
    }
    lists.push(list);
    let of = lists.len();
    found.events = (lists.into_iter().enumerate())
        .map(|(i, list)| json!({ "at": i + 1, "of": of, "list": list }).to_string())
        .collect();
    found
}

/// What's in a folder, by name, whatever the case; nothing that's hidden.
fn entries(folder: &Path) -> Vec<(String, PathBuf)> {
    let Ok(all) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut all: Vec<(String, PathBuf)> = all
        .flatten()
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, entry.path())
        })
        .filter(|(name, _)| !name.starts_with('.'))
        .collect();
    all.sort_by(
        |(a, _), (b, _)| match a.to_lowercase().cmp(&b.to_lowercase()) {
            Ordering::Equal => a.cmp(b),
            order => order,
        },
    );
    all
}

fn ends_with(name: &str, end: &str) -> bool {
    let from = name.len().checked_sub(end.len());
    from.is_some_and(|from| {
        from > 0 && name.as_bytes()[from..].eq_ignore_ascii_case(end.as_bytes())
    })
}

/// The start of a file that's no bigger than `most`: `wanted` bytes of it at most.
fn start_of(path: &Path, most: u64, wanted: u64) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    let about = file.metadata().ok()?;
    if !about.is_file() || about.len() > most {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(wanted).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

/// The letters of Windows-1252 from 0x80 on, where it isn't Latin-1.
const WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

/// A text however Windows' Notepad saved it: UTF-8, UTF-16 or the letters of a western PC.
fn text_of(mut raw: &[u8]) -> String {
    while let Some(rest) = raw.strip_prefix(b"\xEF\xBB\xBF") {
        raw = rest;
    }
    if let Some(wide) = raw.strip_prefix(b"\xFF\xFE") {
        let units = wide.as_chunks::<2>().0.iter();
        let units: Vec<u16> = units.map(|&unit| u16::from_le_bytes(unit)).collect();
        return String::from_utf16_lossy(&units);
    }
    match std::str::from_utf8(raw) {
        Ok(text) => text.to_owned(),
        Err(_) => raw
            .iter()
            .map(|&b| match b {
                0x80..=0x9F => WINDOWS[usize::from(b - 0x80)],
                _ => char::from(b),
            })
            .collect(),
    }
}

fn trim(text: &str) -> &str {
    text.trim_matches(|c| c <= ' ')
}

/// At most 200 bytes of a text, whole letters, on one line. The scripts refuse a name that long.
fn short(text: &str) -> String {
    let letters = text.char_indices();
    letters
        .take_while(|(at, c)| at + c.len_utf8() <= 200)
        .map(|(_, c)| if c.is_ascii_control() { ' ' } else { c })
        .collect()
}

/// Whether the scripts take this name: the same rule as theirs (`Customs.read`).
fn good_name(name: &str) -> bool {
    let left = name.replace(['~', '<', '>', '{', '}', '\u{7F}'], "");
    name.len() <= 128 && (1..=32).contains(&trim(&left).chars().count())
}

/// A model's name: it becomes a picture's.
fn good_model(model: &str) -> bool {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-';
    (1..=40).contains(&model.len()) && model.bytes().all(plain)
}

/// One file, its lines as they are; the sections are only there for the reader. `beside`: what's in its folder.
fn vehicle(
    file: &str,
    path: &Path,
    beside: &[(String, PathBuf)],
    seen: &mut HashSet<String>,
    pictures: &mut HashMap<String, PathBuf>,
) -> Value {
    let text = text_of(&start_of(path, MOST_INI, MOST_INI).unwrap_or_default());
    let mut values: [Option<String>; KEYS.len()] = Default::default();
    let mut other = None;
    for line in text.split(['\r', '\n']).map(trim) {
        if line.is_empty() || line.starts_with([';', '#', '[']) {
            continue;
        }
        let (key, value) = match line.split_once('=') {
            Some((key, value)) => (key, Some(value)),
            None => (line, None),
        };
        let key = trim(key).to_ascii_lowercase();
        let known = KEYS.iter().position(|k| *k == key);
        let (Some(known), Some(value)) = (known, value) else {
            other.get_or_insert(key);
            continue;
        };
        // the first one counts; a note may be behind it (a name may have a ; in it)
        let value = match value.split_once(';') {
            Some((value, _)) if known != NAME => value,
            _ => value,
        };
        values[known].get_or_insert_with(|| trim(value).to_owned());
    }
    let mut values = values.map(Option::unwrap_or_default);
    values[MODEL].make_ascii_lowercase();
    let mut out = Map::new();
    out.insert("file".to_owned(), short(file).into());
    for (key, value) in KEYS.iter().zip(&values) {
        out.insert((*key).to_owned(), short(value).into());
    }
    if let Some(other) = other.filter(|other| !other.is_empty()) {
        out.insert("other".to_owned(), short(&other).into());
    }
    // the first file of a model counts for the scripts (one whose name they refuse doesn't): a later one's picture isn't used
    let model = &values[MODEL];
    if good_name(&values[NAME]) && seen.insert(model.clone()) && good_model(model) {
        let wanted = format!("{}.jpg", &file[..file.len() - ".ini".len()]).to_lowercase();
        let picture = beside
            .iter()
            .find(|(name, _)| name.to_lowercase() == wanted);
        if let Some((_, picture)) = picture {
            if start_of(picture, MOST_PICTURE, 3).is_some_and(|start| start == b"\xFF\xD8\xFF") {
                pictures.insert(format!("custom_{model}"), picture.clone());
                out.insert("pic".to_owned(), true.into());
            } else {
                out.insert("bad_pic".to_owned(), true.into());
            }
        }
    }
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const JPG: &[u8] = b"\xFF\xD8\xFF\xE0 and so on";

    /// A folder of its own, gone with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("rgvi-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            Self(path)
        }

        fn put(&self, file: &str, bytes: impl AsRef<[u8]>) {
            let path = self.0.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, bytes).unwrap();
        }

        fn read(&self) -> (Found, Vec<Value>) {
            let found = read(Some(&self.0.join("data")), Some(&self.0.join("mods")));
            let mut all = Vec::new();
            for (i, event) in found.events.iter().enumerate() {
                assert!(event.len() < 32 << 10);
                let event: Value = serde_json::from_str(event).unwrap();
                assert_eq!(event["at"], i + 1);
                assert_eq!(event["of"], found.events.len());
                all.extend(event["list"].as_array().unwrap().iter().cloned());
            }
            (found, all)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn nothing_there_is_an_empty_list() {
        let (found, all) = Folder::new("nothing").read();
        assert!(all.is_empty() && found.pictures.is_empty() && !found.too_many);
        assert_eq!(found.events.len(), 1);
        assert_eq!(read(None, None).events.len(), 1);
    }

    #[test]
    fn the_lines_go_as_they_are() {
        let folder = Folder::new("lines");
        folder.put(
            "data/vehicles/a.ini",
            "; a note\r\n[needed]\r\n Model = My_Car \r\nname=One; \"Two\"\r\nname=Again\r\nprice=750 ; a note\r\ncolour=red\r\nother=x",
        );
        folder.put("data/vehicles/readme.txt", "model=no");
        let (_, all) = folder.read();
        assert_eq!(
            all,
            [
                json!({"file": "a.ini", "model": "my_car", "name": "One; \"Two\"", "category": "", "price": "750",
                "register": "", "trunk_loadout": "", "trunk_loot_visible": "", "other": "colour"})
            ]
        );
    }

    #[test]
    fn every_way_notepad_saves_is_read() {
        let folder = Folder::new("notepad");
        let text = "model=car\nname=Café";
        let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        folder.put("data/vehicles/a.ini", text);
        folder.put(
            "data/vehicles/b.ini",
            [b"\xEF\xBB\xBF\xEF\xBB\xBF", text.as_bytes()].concat(),
        );
        folder.put("data/vehicles/c.ini", [b"\xFF\xFE", &wide[..]].concat());
        folder.put("data/vehicles/d.ini", b"model=car\nname=Caf\xE9");
        folder.put("data/vehicles/e.ini", b"\xEF\xBB\xBF\xEF\xBB\xBF");
        folder.put("data/vehicles/f.ini", vec![b'a'; (64 << 10) + 1]);
        let (_, all) = folder.read();
        let names: Vec<_> = all
            .iter()
            .map(|one| one["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["Café", "Café", "Café", "Café", "", ""]);
    }

    #[test]
    fn a_vehicles_own_mod_has_its_files_too() {
        let folder = Folder::new("mods");
        folder.put(
            "mods/zcar/plugins/real-garages-vi/vehicles/zcar.INI",
            "model=zcar\nname=Z",
        );
        folder.put("mods/zcar/plugins/real-garages-vi/vehicles/ZCar.JPG", JPG);
        folder.put(
            "mods/acar/plugins/real-garages-vi/vehicles/acar.ini",
            "model=a-car\nname=A",
        );
        folder.put(
            "mods/acar/plugins/real-garages-vi/vehicles/acar.jpg",
            "no picture",
        );
        folder.put(
            "mods/.pengvin/plugins/real-garages-vi/vehicles/no.ini",
            "model=no\nname=No",
        );
        folder.put("data/vehicles/mine.ini", "model=zcar\nname=Mine");
        let (found, all) = folder.read();
        let files: Vec<_> = all
            .iter()
            .map(|one| one["file"].as_str().unwrap())
            .collect();
        assert_eq!(files, ["mine.ini", "acar.ini", "zcar.INI"]); // the player's own counts first
        assert_eq!(all[1]["bad_pic"], true);
        assert!(all[2].get("pic").is_none() && found.pictures.is_empty());
    }

    #[test]
    fn the_first_file_that_counts_has_the_picture() {
        let folder = Folder::new("pictures");
        let long = "x".repeat(33);
        folder.put("data/vehicles/a.ini", format!("model=car\nname={long}"));
        folder.put("data/vehicles/a.jpg", JPG);
        folder.put("data/vehicles/b.ini", "model=CAR\nname=Car");
        folder.put("data/vehicles/b.jpg", JPG);
        folder.put("data/vehicles/c.ini", "model=car\nname=Again");
        folder.put("data/vehicles/c.jpg", JPG);
        folder.put("data/vehicles/d.ini", "model=../car\nname=Out");
        folder.put("data/vehicles/d.jpg", JPG);
        folder.put("data/vehicles/e.ini", "model=big\nname=Big");
        folder.put("data/vehicles/e.jpg", [JPG, &vec![0; 4 << 20]].concat());
        let (found, all) = folder.read();
        let has: Vec<_> = all.iter().map(|one| one.get("pic").is_some()).collect();
        assert_eq!(has, [false, true, false, false, false]);
        assert_eq!(all[4]["bad_pic"], true);
        assert_eq!(found.pictures.len(), 1);
        assert!(found.pictures["custom_car"].ends_with("b.jpg"));
    }

    #[test]
    fn many_files_go_in_several_events() {
        let folder = Folder::new("many");
        let long = "é".repeat(400);
        for i in 0..310 {
            let text = format!("model=car{i}\nname={long}\ncategory={long}\nprice={long}");
            folder.put(&format!("data/vehicles/{i:03}.ini"), text);
        }
        let (found, all) = folder.read();
        assert!(found.too_many && found.events.len() > 7);
        assert_eq!(all.len(), 300);
        assert_eq!(all[299]["name"], "é".repeat(100));
    }

    #[test]
    fn a_name_is_judged_as_the_scripts_do() {
        for good in ["A", "a ~r~<b>", &"é".repeat(32)] {
            assert!(good_name(good), "{good}");
        }
        for bad in [
            "",
            " ",
            "~<>{}",
            &"é".repeat(33),
            &format!("a{}b", " ".repeat(190)),
        ] {
            assert!(!good_name(bad), "{bad}");
        }
    }
}
