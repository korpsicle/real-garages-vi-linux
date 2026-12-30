//! What the main script answers to `ssr.status`, read leniently: a field of the wrong kind counts as missing.

use std::sync::Arc;

use serde_json::Value;

/// An empty Luau table arrives as `{}` rather than `[]`, and one with gaps as an object: every list is read through
/// this.
fn list(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.clone(),
        Value::Object(o) => {
            let mut all: Vec<_> = o.iter().collect();
            all.sort_by_key(|(k, _)| k.parse::<u64>().unwrap_or(u64::MAX));
            all.into_iter().map(|(_, v)| v.clone()).collect()
        }
        _ => Vec::new(),
    }
}

/// The big lists come as JSON text in pieces (VISE caps one message's values and texts).
fn unpacked(v: &Value) -> Result<Value, String> {
    let text = match v {
        Value::Null => return Ok(Value::Null),
        Value::String(s) => s.clone(),
        other => list(other).iter().filter_map(Value::as_str).collect(),
    };
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => super::text::number(n.as_f64().unwrap_or(0.0)),
        _ => String::new(),
    }
}

fn some_text(v: &Value) -> Option<String> {
    Some(text(v)).filter(|t| !t.is_empty())
}

/// Whether the page takes it for a yes, as JavaScript does: the script sends some of these as a number (the id of a
/// registered vehicle).
fn yes(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn count(v: &Value) -> u32 {
    v.as_f64().map_or(0, |n| n.clamp(0.0, 1000.0) as u32)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lot {
    pub id: String,
    pub name: String,
    pub area: String,
    pub blurb: String,
    pub price: f64,
    pub owned: bool,
    pub slots: u32,
    pub used: u32,
    pub water: bool,
    /// "hangar" or "helipad".
    pub air: Option<String>,
    pub max_ft: Option<f64>,
    pub spaces_text: Option<String>,
    /// How big a vehicle its spaces take, in words.
    pub sizes: Option<String>,
    /// A lot for cars with a helipad on it.
    pub pad: bool,
    pub names: Vec<String>,
    pub distance: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quote {
    pub action: Option<String>,
    pub total: f64,
    pub delivery: f64,
    pub repair: f64,
    pub miles: f64,
    pub damage: f64,
    pub free: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Car {
    /// As the script sent it: it goes back in calls.
    pub id: Value,
    pub key: String,
    pub title: String,
    pub category: String,
    pub standout: bool,
    pub parked: bool,
    pub state: String,
    pub away: Option<f64>,
    pub coming: Option<f64>,
    pub lot: String,
    pub lot_name: String,
    pub slot: u32,
    pub space: Option<String>,
    pub boat: bool,
    pub air: bool,
    pub kind: Option<String>,
    pub out: Option<String>,
    pub distance: Option<f64>,
    pub quote: Quote,
    pub spent: f64,
    /// The vehicle a delivery of this one would send home.
    pub sends: Option<String>,
    /// Scuba gear status for an eligible boat: "has", "add", or "swap".
    pub scuba: Option<String>,
    /// Its model, whose picture the title has.
    pub pic: Option<Arc<str>>,
}

/// Scuba gear offered alongside a boat's registration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScubaOffer {
    pub price: f64,
    pub swaps: bool,
}

/// The vehicle the player sits in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub title: String,
    pub category: String,
    /// Its size in words, when it's bigger than standard.
    pub size: Option<String>,
    pub registered: bool,
    pub ok: bool,
    pub fee: Option<f64>,
    pub gift: bool,
    pub estimate: bool,
    pub off_books: bool,
    pub lot: String,
    pub why: String,
    /// "advanced" or "standard".
    pub tracker: Option<String>,
    pub armed: Option<String>,
    /// Feet, and dollars a foot.
    pub boat: Option<(f64, f64)>,
    /// What it is, feet, and dollars a foot.
    pub air: Option<(String, f64, f64)>,
    pub scuba: Option<ScubaOffer>,
}

/// A lot a vehicle can be moved to, with its free spaces that take it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Destination {
    pub lot: String,
    /// The lot it's kept at now.
    pub here: bool,
    pub miles: f64,
    /// As the script sent it: it goes back in the call.
    pub total: Value,
    /// One of the driver's free runs.
    pub free: bool,
    pub spaces: Vec<Space>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Space {
    pub number: Value,
    pub name: String,
}

impl Destination {
    /// Reads the answer to `ssr.moves`, JSON text in pieces.
    pub fn read(v: &Value) -> Result<Vec<Self>, String> {
        let pieces = list(v);
        let all = if pieces.first().is_some_and(Value::is_string) {
            list(&unpacked(v)?)
        } else {
            pieces
        };
        Ok(all
            .iter()
            .map(|m| Self {
                lot: text(&m["lot"]),
                here: yes(&m["here"]),
                miles: m["miles"].as_f64().unwrap_or(0.0),
                total: m["total"].clone(),
                free: yes(&m["free"]),
                spaces: list(&m["spaces"])
                    .iter()
                    .map(|s| Space {
                        number: s["i"].clone(),
                        name: text(&s["name"]),
                    })
                    .collect(),
            })
            .collect())
    }

    pub fn cost(&self) -> f64 {
        self.total.as_f64().unwrap_or(0.0)
    }
}

/// The vehicles come ahead of the status they belong to, in messages of their own (`ssr.cars`).
#[derive(Default)]
pub struct Parcel {
    at: String,
    parts: std::collections::BTreeMap<u64, String>,
}

impl Parcel {
    pub fn add(&mut self, v: &Value) {
        let at = text(&v["at"]);
        if at != self.at {
            self.at = at;
            self.parts.clear();
        }
        let part = list(&v["text"]).iter().filter_map(Value::as_str).collect();
        self.parts
            .insert(v["i"].as_f64().unwrap_or(0.0) as u64, part);
    }

    /// `status` with its vehicles in it; nothing while they aren't all here.
    pub fn fill(&self, status: &Value) -> Option<Value> {
        let at = text(&status["cars_at"]);
        if at.is_empty() {
            return Some(status.clone());
        }
        let of = status["cars_of"].as_f64().unwrap_or(0.0) as usize;
        if at != self.at || self.parts.len() < of {
            return None;
        }
        let mut whole = status.clone();
        whole["cars"] = self
            .parts
            .values()
            .map(String::as_str)
            .collect::<String>()
            .into();
        Some(whole)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Message {
    pub id: String,
    pub text: String,
    pub preview: String,
    pub read: bool,
    pub link: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Payment {
    pub kind: String,
    pub what: String,
    pub amount: f64,
    pub ago: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Driver {
    pub name: String,
    pub hired: bool,
    pub offered: bool,
    pub price: f64,
    pub per_day: f64,
    pub left: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub open: bool,
    pub why: String,
    pub llc: bool,
    pub llc_fee: f64,
    pub scuba_price: f64,
    pub keep: f64,
    pub bank: Option<f64>,
    pub cash: Option<f64>,
    pub lots: Vec<Lot>,
    pub cars: Vec<Car>,
    pub messages: Vec<Message>,
    pub unread: f64,
    /// Which of Marv's texts the player wants: "all", "some" or "none".
    pub texts: String,
    /// The language the script speaks: "en", "fr".
    pub lang: String,
    /// The one picked in the app; none when it's the game's.
    pub lang_choice: Option<String>,
    /// The game's; none when Sunshine isn't in it.
    pub lang_game: Option<String>,
    pub platform: bool,
    pub notes: Vec<String>,
    pub current: Option<Offer>,
    pub driver: Option<Driver>,
    pub spent_total: f64,
    pub spent_kinds: Vec<(String, f64)>,
    pub payments: Vec<Payment>,
}

impl Status {
    /// Reads an answer; nothing when the script sent no status, and why when it can't be read.
    pub fn read(v: &Value) -> Result<Option<Self>, String> {
        if !v.is_object() {
            return Ok(None);
        }
        if !yes(&v["open"]) {
            return Ok(Some(Self {
                why: text(&v["why"]),
                lang: text(&v["lang"]),
                ..Self::default()
            }));
        }
        let packed = yes(&v["packed"]);
        let part = |key: &str| {
            if packed {
                unpacked(&v[key])
            } else {
                Ok(v[key].clone())
            }
        };
        let spending = part("spending")?;
        let lots: Vec<Lot> = list(&part("lots")?).iter().map(lot).collect();
        let car_fields: Vec<String> = list(&v["car_fields"]).iter().map(text).collect();
        let sends = &v["sends"];
        let cars: Vec<Car> = list(&part("cars")?)
            .iter()
            .map(|row| {
                let expanded = if !car_fields.is_empty() && !row.is_object() {
                    let vals = list(row);
                    let mut map = serde_json::Map::new();
                    for (k, x) in car_fields.iter().zip(vals) {
                        if x != Value::Bool(false) {
                            map.insert(k.clone(), x);
                        }
                    }
                    Value::Object(map)
                } else {
                    row.clone()
                };
                let mut c = car(&expanded);
                if c.lot_name.is_empty() {
                    c.lot_name = lots
                        .iter()
                        .find(|l| l.id == c.lot)
                        .map_or_else(|| c.lot.clone(), |l| l.name.clone());
                }
                if c.sends.is_none()
                    && c.parked
                    && !c.air
                    && let Some(out) = &c.out
                    && sends.is_object()
                {
                    c.sends = some_text(&sends[out]);
                }
                c
            })
            .collect();
        Ok(Some(Self {
            open: true,
            why: String::new(),
            llc: yes(&v["llc"]),
            llc_fee: v["llc_fee"].as_f64().unwrap_or(0.0),
            scuba_price: v["scuba_price"].as_f64().unwrap_or(0.0),
            keep: v["keep"].as_f64().filter(|k| *k > 0.0).unwrap_or(2.0),
            bank: v["bank"].as_f64().filter(|b| *b >= 0.0),
            cash: v["cash"].as_f64().filter(|c| *c >= 0.0),
            lots,
            cars,
            messages: list(&part("messages")?).iter().map(message).collect(),
            unread: v["unread"].as_f64().unwrap_or(0.0),
            lang: text(&v["lang"]),
            lang_choice: some_text(&v["lang_choice"]).filter(|l| l != "auto"),
            lang_game: some_text(&v["lang_game"]),
            texts: match some_text(&v["texts"]).as_deref() {
                Some("some") => "some".to_owned(),
                Some("none") => "none".to_owned(),
                _ => "all".to_owned(),
            },
            platform: v["platform"] != Value::Bool(false),
            notes: list(&v["notes"]).iter().map(text).collect(),
            current: v["current"].is_object().then(|| offer(&v["current"])),
            driver: v["driver"].is_object().then(|| driver(&v["driver"])),
            spent_total: spending["total"].as_f64().unwrap_or(0.0),
            spent_kinds: list(&spending["kinds"])
                .iter()
                .map(|k| (text(&k["name"]), k["amount"].as_f64().unwrap_or(0.0)))
                .filter(|k| k.1 != 0.0)
                .collect(),
            payments: list(&spending["recent"]).iter().map(payment).collect(),
        }))
    }

    pub fn lot(&self, id: &str) -> Option<&Lot> {
        self.lots.iter().find(|l| l.id == id)
    }

    pub fn car(&self, key: &str) -> Option<&Car> {
        self.cars.iter().find(|c| c.key == key)
    }

    pub fn texts_choice(&self) -> &'static str {
        match self.texts.as_str() {
            "some" => "some",
            "none" => "none",
            _ => "all",
        }
    }
}

fn lot(v: &Value) -> Lot {
    Lot {
        id: text(&v["id"]),
        name: text(&v["name"]),
        area: text(&v["area"]),
        blurb: text(&v["blurb"]),
        price: v["price"].as_f64().unwrap_or(0.0),
        owned: yes(&v["owned"]),
        slots: count(&v["slots"]).min(64),
        used: count(&v["used"]),
        water: yes(&v["water"]),
        air: some_text(&v["air"]),
        max_ft: v["max_ft"].as_f64().filter(|f| *f > 0.0),
        spaces_text: some_text(&v["spaces_text"]),
        sizes: some_text(&v["sizes"]),
        pad: yes(&v["pad"]),
        names: list(&v["names"]).iter().map(text).collect(),
        distance: v["distance"].as_f64(),
    }
}

fn car(v: &Value) -> Car {
    let q = &v["quote"];
    let amount = |key: &str| q[key].as_f64().unwrap_or(0.0);
    Car {
        id: v["id"].clone(),
        key: text(&v["id"]),
        title: text(&v["title"]),
        category: text(&v["category"]),
        standout: yes(&v["standout"]),
        parked: yes(&v["parked"]),
        state: text(&v["state"]),
        away: v["away"].as_f64(),
        coming: v["coming"].as_f64(),
        lot: text(&v["lot"]),
        lot_name: text(&v["lot_name"]),
        slot: count(&v["slot"]),
        space: some_text(&v["space"]),
        boat: yes(&v["boat"]) || v["category"] == "Boats",
        air: yes(&v["air"]) || v["category"] == "Planes" || v["category"] == "Helicopters",
        kind: some_text(&v["kind"]),
        out: some_text(&v["out"]),
        distance: v["distance"].as_f64(),
        quote: Quote {
            action: some_text(&q["action"]),
            total: amount("total"),
            delivery: amount("delivery"),
            repair: amount("repair"),
            miles: amount("miles"),
            damage: amount("damage"),
            free: yes(&q["free"]),
        },
        spent: v["spent"].as_f64().unwrap_or(0.0),
        sends: some_text(&v["sends"]),
        scuba: some_text(&v["scuba"]),
        pic: some_text(&v["pic"]).map(Arc::from),
    }
}

fn offer(v: &Value) -> Offer {
    let size = |o: &Value| {
        (
            o["feet"].as_f64().unwrap_or(0.0),
            o["per_foot"].as_f64().unwrap_or(0.0),
        )
    };
    Offer {
        title: text(&v["title"]),
        category: text(&v["category"]),
        size: some_text(&v["size"]),
        registered: yes(&v["registered"]),
        ok: yes(&v["ok"]),
        fee: v["fee"].as_f64(),
        gift: yes(&v["gift"]),
        estimate: yes(&v["estimate"]),
        off_books: yes(&v["off_books"]),
        lot: text(&v["lot"]),
        why: text(&v["why"]),
        tracker: some_text(&v["tracker"]),
        armed: v["armed"].is_object().then(|| text(&v["armed"]["label"])),
        boat: v["boat"].is_object().then(|| size(&v["boat"])),
        air: v["air"].is_object().then(|| {
            let (feet, per_foot) = size(&v["air"]);
            (text(&v["air"]["what"]), feet, per_foot)
        }),
        scuba: v["scuba"].is_object().then(|| ScubaOffer {
            price: v["scuba"]["price"].as_f64().unwrap_or(0.0),
            swaps: yes(&v["scuba"]["swaps"]),
        }),
    }
}

fn message(v: &Value) -> Message {
    Message {
        id: text(&v["id"]),
        text: text(&v["text"]),
        preview: text(&v["preview"]),
        read: v["read"].as_bool().unwrap_or(!v["read"].is_null()),
        link: some_text(&v["link"]),
    }
}

fn payment(v: &Value) -> Payment {
    Payment {
        kind: text(&v["kind"]),
        what: text(&v["what"]),
        amount: v["amount"].as_f64().unwrap_or(0.0),
        ago: v["ago"].as_f64().unwrap_or(0.0),
    }
}

fn driver(v: &Value) -> Driver {
    let n = |key: &str| v[key].as_f64().unwrap_or(0.0);
    Driver {
        name: text(&v["name"]),
        hired: yes(&v["hired"]),
        offered: yes(&v["offered"]),
        price: n("price"),
        per_day: n("per_day"),
        left: n("left"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn packed_lists_are_joined_and_read() {
        let v = json!({
            "open": true, "packed": true, "llc": true, "llc_fee": 25000, "bank": -1, "cash": 420,
            "lots": ["[{\"id\":\"a\",\"na", "me\":\"Lot A\",\"owned\":true,\"slots\":3}]"],
            "car_fields": ["id", "title", "parked", "state", "lot", "slot", "out"],
            "cars": "[[7,\"Dubsta\",true,\"parked\",\"a\",2,\"car\"]]",
            "sends": {"car": "Vapid Dominator"},
            "messages": ["{}"], "notes": {}, "spending": ["{\"total\":5,\"kinds\":[{\"name\":\"Lots\",\"amount\":0}],\"recent\":{}}"],
        });
        let s = Status::read(&v).unwrap().unwrap();
        assert_eq!((s.lots[0].name.as_str(), s.lots[0].slots), ("Lot A", 3));
        assert_eq!(
            (
                s.cars[0].key.as_str(),
                s.cars[0].slot,
                s.cars[0].lot_name.as_str(),
                s.cars[0].sends.as_deref()
            ),
            ("7", 2, "Lot A", Some("Vapid Dominator"))
        );
        assert_eq!(s.bank, None, "a bank below zero means it isn't known");
        assert_eq!(s.cash, Some(420.0));
        assert!(
            s.messages.is_empty()
                && s.notes.is_empty()
                && s.payments.is_empty()
                && s.spent_kinds.is_empty()
        );
        assert_eq!(s.keep, 2.0);
    }

    #[test]
    fn vehicles_come_ahead_in_pieces() {
        let mut p = Parcel::default();
        let status = json!({"open": true, "packed": true, "cars_at": "9-1", "cars_of": 2});
        p.add(&json!({"at": "8-1", "i": 1, "of": 1, "text": ["[]"]}));
        assert_eq!(p.fill(&status), None, "another status's");
        p.add(&json!({"at": "9-1", "i": 2, "of": 2, "text": ["\"b\"}]"]}));
        assert_eq!(p.fill(&status), None, "half of them");
        p.add(&json!({"at": "9-1", "i": 1, "of": 2, "text": ["[{\"id\":7,", "\"title\":"]}));
        let s = Status::read(&p.fill(&status).unwrap()).unwrap().unwrap();
        assert_eq!((s.cars.len(), s.cars[0].title.as_str()), (1, "b"));
        let old = json!({"open": true});
        assert_eq!(p.fill(&old), Some(old.clone()), "a status without any");
    }

    #[test]
    fn closed_and_missing_and_broken() {
        let s = Status::read(&json!({"open": false, "why": "Load a story"}))
            .unwrap()
            .unwrap();
        assert_eq!((s.open, s.why.as_str()), (false, "Load a story"));
        assert_eq!(Status::read(&Value::Null), Ok(None));
        assert!(Status::read(&json!({"open": true, "packed": true, "lots": ["[{"]})).is_err());
    }

    #[test]
    fn scuba_fields_are_read() {
        let v = json!({
            "open": true, "packed": true, "llc": true, "scuba_price": 1500,
            "lots": "[]",
            "car_fields": ["id", "title", "boat", "state", "lot", "slot", "scuba"],
            "cars": "[[3,\"Nagasaki Dinghy\",true,\"with_you\",\"m\",1,\"swap\"],[4,\"Squalo\",true,\"parked\",\"m\",2,false]]",
            "messages": "[]", "spending": "{}",
            "current": {"title": "Dinghy", "ok": true, "fee": 5000, "lot": "Marina", "scuba": {"part": 123, "price": 1500, "swaps": true}}
        });
        let s = Status::read(&v).unwrap().unwrap();
        assert_eq!(s.scuba_price, 1500.0);
        assert_eq!(s.cars[0].scuba.as_deref(), Some("swap"));
        assert_eq!(s.cars[1].scuba, None);
        assert_eq!(
            s.current.as_ref().and_then(|o| o.scuba.as_ref()),
            Some(&ScubaOffer {
                price: 1500.0,
                swaps: true
            })
        );
    }

    #[test]
    fn platform_defaults_to_built_up() {
        let open = |platform: Option<Value>| {
            let mut v = json!({"open": true});
            if let Some(p) = platform {
                v["platform"] = p;
            }
            Status::read(&v).unwrap().unwrap().platform
        };
        assert!(open(None));
        assert!(open(Some(json!(true))));
        assert!(!open(Some(json!(false))));
    }
}
