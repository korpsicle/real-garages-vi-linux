//! The Sunshine app: what pressing does, what it asks the main script, and that every screen draws.
//! `RGVI_PREVIEW=<folder> cargo test --test app` also writes the screens there as PNG files.

use real_garages_vi::phone::app::{App, Screen};
use real_garages_vi::phone::canvas::{Canvas, PIXEL_H, PIXEL_W};
use real_garages_vi::phone::pictures::{Pictures, Pixels};
use serde_json::{Value, json};

const APP: &str = "scripts/real_garages_phone/apps/sunshine";

/// The app with a script that answers `ssr.status` with `status`.
struct Phone {
    app: App,
    canvas: Canvas,
    now: f64,
    status: Value,
    /// Every other call, for the test to answer.
    calls: Vec<(u64, String, Value)>,
    left: bool,
}

impl Phone {
    fn new(status: Value) -> Self {
        let marv = include_bytes!("../scripts/real_garages_phone/apps/sunshine/marv.png");
        let mut phone = Self {
            app: App::new(0.0, 1, APP.into()),
            canvas: Canvas::new(Some(marv)),
            now: 0.0,
            status,
            calls: Vec::new(),
            left: false,
        };
        phone.pass(0.1);
        phone
    }

    fn pass(&mut self, seconds: f64) {
        let until = self.now + seconds;
        while self.now < until {
            self.now += 0.016;
            self.app.tick(self.now, &self.canvas.fonts);
            self.collect();
        }
    }

    fn collect(&mut self) {
        for m in self.app.take_messages() {
            match m["t"].as_str() {
                Some("exit") => self.left = true,
                Some("call") => {
                    let (id, name) = (
                        m["id"].as_u64().unwrap(),
                        m["fn"].as_str().unwrap().to_owned(),
                    );
                    match name.as_str() {
                        "ssr.status" => self.reply(id, true, self.status.clone()),
                        "ssr.version" => self.reply(id, true, "0.35.0".into()),
                        _ => self.calls.push((id, name, m["args"].clone())),
                    }
                }
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(self.app.take_logs(), Vec::<String>::new());
    }

    fn reply(&mut self, id: u64, ok: bool, v: Value) {
        self.app.message(
            self.now,
            &json!({"t": "reply", "id": id, "ok": ok, "v": v}),
            &self.canvas.fonts,
        );
        self.collect();
    }

    fn press(&mut self, buttons: &str) {
        for b in buttons.split_whitespace() {
            self.app
                .message(self.now, &json!({"t": "pad", "b": b}), &self.canvas.fonts);
            self.collect();
        }
    }

    /// Moves down until `key` has the focus.
    fn down_to(&mut self, key: &str) {
        for _ in 0..40 {
            if self.app.focus() == Some(key) {
                return;
            }
            self.press("down");
        }
        panic!("no way down to {key} (at {:?})", self.app.focus());
    }

    fn call(&mut self) -> (u64, String, Value) {
        assert_eq!(self.calls.len(), 1, "{:?}", self.calls);
        self.calls.remove(0)
    }

    fn shot(&mut self, name: &str) -> Vec<u8> {
        self.app.draw(&mut self.canvas);
        let pixels = self.canvas.pixels();
        assert_eq!(pixels.len(), (PIXEL_W * PIXEL_H * 4) as usize);
        assert!(
            pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "{name}: a pixel that isn't opaque"
        );
        if let Some(folder) = std::env::var_os("RGVI_PREVIEW") {
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(
                std::path::Path::new(&folder).join(format!("{name}.png")),
                self.canvas.png(),
            )
            .unwrap();
        }
        pixels.to_vec()
    }
}

/// As the main script packs its lists: JSON text in pieces.
fn pack(v: &Value) -> Value {
    let text = v.to_string();
    let chars: Vec<char> = text.chars().collect();
    chars
        .chunks(700)
        .map(|c| Value::from(c.iter().collect::<String>()))
        .collect()
}

fn lots() -> Value {
    json!([
        {"id": "ocean", "name": "Ocean Beach Lot", "area": "Ocean Beach", "price": 85000, "owned": true, "slots": 4,
         "used": 3, "distance": 240, "sizes": "up to large",
         "blurb": "Four spaces behind the strip, a short walk from the sand."},
        {"id": "marina", "name": "Portwatch Marina", "area": "Port Gellhorn", "price": 140000, "owned": true, "slots": 2,
         "used": 1, "distance": 9800, "water": true, "max_ft": 62, "names": ["Slip 1", "Slip 2"]},
        {"id": "field", "name": "Grassrivers Airfield", "area": "Grassrivers", "price": 450000, "owned": false,
         "slots": 2, "used": 0, "distance": 31000, "air": "hangar", "names": ["Hangar", "Pad"],
         "spaces_text": "1 Aircraft Stand and 1 Helipad", "blurb": "Room for a plane and a helicopter."},
        {"id": "keys", "name": "A Lot With A Name Far Too Long For One Line", "area": "Leonida Keys", "price": 0,
         "owned": false, "slots": 1, "used": 0, "distance": 52000},
    ])
}

fn quote(action: &str, total: i64, damage: i64) -> Value {
    json!({"action": action, "total": total, "delivery": 350, "repair": total - 350, "free": false, "miles": 1.4, "damage": damage})
}

fn car_fields() -> Value {
    json!([
        "id", "title", "category", "standout", "parked", "state", "away", "coming", "lot", "slot",
        "space", "boat", "air", "kind", "out", "distance", "quote", "spent", "scuba"
    ])
}

fn cars() -> Value {
    json!([
        [
            1,
            "Vapid Dominator",
            "Muscle",
            false,
            true,
            "parked",
            false,
            false,
            "ocean",
            1,
            "Space 1",
            false,
            false,
            "land",
            "car",
            240,
            quote("deliver", 1850, 22),
            12500,
            false
        ],
        [
            2,
            "Valiant Tempesta",
            "Super",
            true,
            false,
            "out",
            1300,
            false,
            "ocean",
            2,
            "Space 2",
            false,
            false,
            "land",
            "car",
            240,
            quote("deliver", 350, 0),
            0,
            false
        ],
        [
            3,
            "Nagasaki Dinghy",
            "Boats",
            false,
            false,
            "with_you",
            false,
            false,
            "marina",
            1,
            "Slip 1",
            true,
            false,
            "water",
            "water",
            false,
            {},
            0,
            "add"
        ],
        [
            4,
            "Western Bagger",
            "Motorcycles",
            false,
            false,
            "wrecked",
            60,
            false,
            "ocean",
            4,
            "Space 4",
            false,
            false,
            "land",
            "bike",
            false,
            quote("replace", 9000, 100),
            0,
            false
        ],
    ])
}

fn status() -> Value {
    json!({
        "open": true, "version": "0.35.0", "llc": true, "llc_fee": 25000, "scuba_price": 1500, "keep": 2, "bank": 1234567, "cash": 500, "packed": true,
        "lots": pack(&lots()), "cars": pack(&cars()), "car_fields": car_fields(), "sends": {"car": "Valiant Tempesta"},
        "unread": 1, "notes": ["Dominator parked at Ocean Beach Lot", "bought Ocean Beach Lot"],
        "messages": pack(&json!([
            {"id": "hello", "read": true, "preview": "You're about to have", "text": "You're about to have more cars than parking.", "link": "letter"},
            {"id": "lots", "read": true, "preview": "New listings", "text": "New listings are up. The airfield won't last, and neither will the seller.", "link": "market"},
            {"id": "driver", "read": false, "preview": "Need a driver?", "text": "I know a guy. Drives anything, fixes most of it.", "link": "driver"},
        ])),
        "spending": pack(&json!({"total": 247500, "kinds": [{"name": "Lots", "amount": 225000}, {"name": "Repairs", "amount": 0},
            {"name": "Registrations", "amount": 22500}], "recent": [
            {"kind": "reg", "amount": 12500, "what": "Vapid Dominator", "ago": 0},
            {"kind": "delivery", "amount": -350, "what": "Vapid Dominator", "ago": 1},
            {"kind": "lot", "amount": 85000, "what": "Ocean Beach Lot", "ago": 5}, {"kind": "lot", "amount": 85000, "what": "Ocean Beach Lot", "ago": 5}]})),
        "driver": {"name": "Dex", "hired": false, "offered": true, "price": 75000, "per_day": 3, "left": 3},
        "current": {"title": "Grotti Cheetah", "category": "Super", "ok": true, "fee": 18200, "lot": "Ocean Beach Lot", "estimate": true},
    })
}

/// `status` with some fields replaced.
fn with(fields: Value) -> Value {
    let mut s = status();
    for (k, v) in fields.as_object().unwrap() {
        s[k] = v.clone();
    }
    s
}

#[test]
fn starts_at_home_on_the_first_thing_to_press() {
    let mut p = Phone::new(status());
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Home), Some("home/offer"))
    );
    p.shot("home");
    p.press("up");
    assert_eq!(p.app.focus(), Some("home/offer"));
    // with you first, then what's out, then parked
    let order: Vec<String> = (0..4)
        .map(|_| {
            p.press("down");
            p.app.focus().unwrap().to_owned()
        })
        .collect();
    assert_eq!(
        order,
        ["home/car/3", "home/car/2", "home/car/4", "home/car/1"]
    );
    assert!(p.app.scroll() > 0.0);
    p.shot("home_cars");
    p.down_to("home/tools");
    p.shot("home_end");
    p.press("b");
    assert!(p.left, "B at home leaves the app");
}

#[test]
fn back_returns_to_what_opened_the_screen() {
    let mut p = Phone::new(status());
    p.down_to("home/car/4");
    p.press("a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Car), Some("car/deliver"))
    );
    p.shot("car");
    p.press("b");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Home), Some("home/car/4"))
    );
    assert!(!p.left);
    // a lot, one of its vehicles, and back twice
    p.down_to("home/lot/ocean");
    p.press("a");
    p.shot("lot");
    assert_eq!(p.app.focus(), Some("lot/gps"));
    p.down_to("lot/car/2");
    p.shot("lot_spaces");
    p.press("a");
    assert_eq!(p.app.screen(), Some(Screen::Car));
    p.press("b");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Lot), Some("lot/car/2"))
    );
    p.press("b");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Home), Some("home/lot/ocean"))
    );
}

#[test]
fn registering_asks_first_and_says_how_it_went() {
    let mut p = Phone::new(status());
    p.press("a");
    let sheet = p.app.asking().unwrap();
    assert_eq!(
        (sheet.title.as_str(), sheet.amount),
        ("Register the Grotti Cheetah?", Some(18200.0))
    );
    assert_eq!(
        sheet.detail,
        "It's kept at Ocean Beach Lot. The fee is an estimate for this model."
    );
    assert_eq!(p.app.focus(), Some("sheet/yes"));
    p.shot("sheet");
    p.press("left");
    assert_eq!(p.app.focus(), Some("sheet/no"));
    p.press("down up a");
    assert!(p.app.asking().is_none() && p.calls.is_empty());
    assert_eq!(p.app.focus(), Some("home/offer"));

    p.press("a b");
    assert!(
        p.app.asking().is_none() && p.calls.is_empty() && !p.left,
        "B only closes the question"
    );

    p.press("a a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.register", &json!([])));
    p.reply(
        id,
        true,
        with(json!({"current": {"title": "Grotti Cheetah", "registered": 7}})),
    );
    assert_eq!(
        p.app.toast(),
        Some("Registered. Leave it on a free space at the lot to park it.")
    );
    let (_, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("notify", &json!(["Registered."])));
    assert_eq!(
        p.app.focus(),
        Some("home/car/3"),
        "the card to press is gone"
    );
    p.shot("registered");
    p.pass(4.0);
    assert_eq!(p.app.toast(), None);
}

#[test]
fn a_refusal_and_a_silence_are_said() {
    let mut p = Phone::new(status());
    p.press("a a");
    let (id, ..) = p.call();
    p.reply(id, false, "The bank said no.".into());
    assert_eq!(p.app.toast(), Some("The bank said no."));
    p.shot("refused");
    p.press("a a");
    let (id, ..) = p.call();
    p.pass(5.1);
    assert_eq!(p.app.toast(), Some("ssr.register: no answer from the game"));
    p.reply(id, true, status());
    assert_eq!(
        p.app.toast(),
        Some("ssr.register: no answer from the game"),
        "too late"
    );
}

#[test]
fn buying_a_lot() {
    let mut p = Phone::new(status());
    p.down_to("home/market");
    p.press("a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Market), Some("market/ocean"))
    );
    p.shot("market");
    p.down_to("market/field");
    p.shot("market_field");
    p.press("a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Lot), Some("lot/buy"))
    );
    p.shot("lot_for_sale");
    p.press("a");
    assert_eq!(
        p.app.asking().unwrap().detail,
        "1 Aircraft Stand and 1 Helipad, owned by Sunshine Storage & Registry LLC."
    );
    p.press("a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.buy_lot", &json!(["field"])));
    let mut all = lots();
    all[2]["owned"] = true.into();
    p.status = with(json!({"lots": pack(&all)}));
    p.reply(id, true, p.status.clone());
    assert_eq!(
        p.app.toast(),
        Some("You own Grassrivers Airfield. Bring a plane or helicopter there to register it.")
    );
    assert_eq!(p.app.focus(), Some("lot/gps"), "nothing left to buy");
}

#[test]
fn deliveries_repairs_and_free_runs() {
    let mut p = Phone::new(status());
    p.down_to("home/car/1");
    p.press("a a");
    assert_eq!(
        p.app.asking().unwrap().detail,
        "Delivery $350 (1.4 mi) + repairs $1,500. Brought to a road near you and marked on your map. \
         Your Valiant Tempesta goes back to its space."
    );
    p.shot("deliver");
    p.press("a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.deliver", &json!([1])));
    p.reply(id, true, status());
    assert_eq!(
        p.app.toast(),
        Some("Your Vapid Dominator is on its way. Your Valiant Tempesta goes back to its space.")
    );
    assert!(!p.left, "the app stays open through the look at the sky");

    // a wreck beside you is replaced on the spot
    let mut p = Phone::new(status());
    p.down_to("home/car/4");
    p.press("a a");
    assert_eq!(p.app.asking().unwrap().title, "Replace the Western Bagger?");
    p.press("a");
    let (id, ..) = p.call();
    p.reply(id, true, status());
    assert!(!p.left && p.app.toast().is_none());

    // a free run asks nothing
    let mut all = cars();
    all[1][16]["free"] = true.into();
    let driver = json!({"name": "Dex", "hired": true, "price": 75000, "per_day": 3, "left": 2});
    let mut p = Phone::new(with(
        json!({"cars": pack(&all), "sends": {}, "driver": driver}),
    ));
    p.down_to("home/driver");
    p.press("a");
    assert!(p.app.asking().is_none(), "Dex is hired already");
    p.press(&"up ".repeat(12));
    p.down_to("home/car/2");
    p.press("a a");
    let (id, ..) = p.call();
    p.reply(id, true, p.status.clone());
    assert_eq!(
        p.app.toast(),
        Some("Dex is bringing your Valiant Tempesta.")
    );
    assert!(!p.left);
}

#[test]
fn cancelling_starts_on_no_and_leaves_the_vehicles_page() {
    let mut p = Phone::new(status());
    p.down_to("home/car/1");
    p.press("a");
    p.down_to("car/cancel");
    p.press("a");
    assert_eq!(p.app.focus(), Some("sheet/no"));
    p.shot("cancel");
    p.press("right a");
    let (id, name, _) = p.call();
    assert_eq!(name, "ssr.unregister");
    let mut all = cars();
    all.as_array_mut().unwrap().remove(0);
    p.status = with(json!({"cars": pack(&all)}));
    p.reply(id, true, p.status.clone());
    assert_eq!(
        p.app.screen(),
        Some(Screen::Home),
        "its page is gone with it"
    );
    assert_eq!(p.app.toast(), Some("Vapid Dominator is off the books."));
}

#[test]
fn marvs_messages_are_read_once_opened() {
    let mut p = Phone::new(status());
    p.down_to("home/mail");
    p.press("a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Thread), Some("mail/driver")),
        "on the newest"
    );
    let (id, name, _) = p.call();
    assert_eq!(name, "ssr.read_all");
    p.pass(2.0);
    assert!(p.calls.is_empty(), "asked once while it's waiting");
    p.status = with(json!({"unread": 0}));
    p.reply(id, true, p.status.clone());
    p.shot("mail");
    p.press("a");
    assert_eq!(p.app.asking().unwrap().title, "Put Dex on retainer?");
    p.press("b up a");
    assert_eq!(p.app.screen(), Some(Screen::Market));
    p.press("b up a");
    assert_eq!(p.app.screen(), Some(Screen::Letter));
    p.shot("letter_filed");
    p.press("b b");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Home), Some("home/mail"))
    );
}

#[test]
fn starter_space_and_llc_letter() {
    // before Marv gives the starter space, Sunshine is closed
    let unowned = json!([lots()[2]]);
    let p = Phone::new(with(
        json!({"llc": false, "lots": pack(&unowned), "current": null}),
    ));
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Closed), None)
    );

    // with the free starter space, home opens with Form your LLC instead of Lots for Sale
    let gift_offer = json!({"title": "Grotti Cheetah", "category": "Super", "ok": true, "fee": 0, "gift": true, "lot": "Ocean Beach Lot"});
    let mut p = Phone::new(with(
        json!({"llc": false, "gift": true, "current": gift_offer}),
    ));
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Home), Some("home/offer"))
    );
    p.shot("home_starter");
    p.down_to("home/letter");
    p.press("a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Letter), Some("form-llc"))
    );
    p.shot("letter");
    p.press("a a");
    let (id, name, _) = p.call();
    assert_eq!(name, "ssr.form_llc");
    p.reply(id, true, status());
    assert_eq!(p.app.screen(), Some(Screen::Letter));
    p.press("b");
    assert_eq!(p.app.screen(), Some(Screen::Home));
}

#[test]
fn closed_without_a_story_or_a_script() {
    let mut p = Phone::new(json!({"open": false, "why": "Load a story save to open Sunshine."}));
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Closed), None)
    );
    p.shot("closed");
    p.press("a up down left");
    p.press("b");
    assert!(p.left);

    // nobody answers at all
    let mut canvas = Canvas::new(None);
    let mut app = App::new(0.0, 1, APP.into());
    app.tick(0.0, &canvas.fonts);
    assert_eq!(app.screen(), None);
    assert!(app.draw(&mut canvas));
    app.tick(5.0, &canvas.fonts);
    assert_eq!(app.screen(), Some(Screen::Closed));
}

#[test]
fn spending_about_and_the_empty_books() {
    let mut p = Phone::new(status());
    p.down_to("home/spend");
    p.press("a");
    assert_eq!(p.app.focus(), Some("spend/card"));
    p.shot("spend");
    p.press("down down down down");
    assert_eq!(p.app.focus(), Some("spend/lot|85000|Ocean Beach Lot|5#2"));
    p.press("b down a");
    assert_eq!(p.app.screen(), Some(Screen::Settings));
    p.press("b down a");
    assert_eq!(p.app.screen(), Some(Screen::Tools));
    p.shot("about");

    let nothing = json!({"cars": pack(&json!({})), "lots": pack(&json!([lots()[2]])), "messages": pack(&json!({})),
        "spending": pack(&json!({"total": 0, "kinds": {}, "recent": {}})), "notes": {}, "driver": null, "unread": 0,
        "current": {"title": "Declasse Vigero", "category": "Muscle", "fee": 4100, "tracker": "advanced"}});
    let mut p = Phone::new(with(nothing));
    p.shot("empty");
    p.down_to("home/spend");
    p.press("a");
    p.shot("spend_empty");
}

#[test]
fn settings_chooses_marvs_texts() {
    let mut p = Phone::new(with(json!({"texts": "some"})));
    p.down_to("home/settings");
    p.press("a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Settings), Some("settings/some")),
        "focus starts on the active choice"
    );
    p.shot("settings");
    p.press("down a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.set_texts", &json!(["none"])));
    p.status = with(json!({"texts": "none"}));
    p.reply(id, true, p.status.clone());
    assert_eq!(p.app.toast(), None);
    assert_eq!(p.app.focus(), Some("settings/none"));
    p.shot("settings_none");
    // a rejection shows an error toast
    p.press("up a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.set_texts", &json!(["some"])));
    p.reply(id, false, "Could not save.".into());
    assert_eq!(p.app.toast(), Some("Could not save."));
    p.press("b");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Home), Some("home/settings"))
    );
    // unknown or missing texts defaults to "all"
    let mut p = Phone::new(with(json!({"texts": "bogus"})));
    p.down_to("home/settings");
    p.press("a");
    assert_eq!(p.app.focus(), Some("settings/all"));
}

#[test]
fn settings_chooses_rafi_at_wild_hog_point() {
    // Missing platform in the script's status means Built Up, as upstream's s.platform !== false.
    let mut p = Phone::new(with(json!({"texts": "all"})));
    p.down_to("home/settings");
    p.press("a");
    assert_eq!(p.app.focus(), Some("settings/all"));
    p.down_to("settings/built");
    p.press("a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.set_platform", &json!([true])));
    p.status = with(json!({"platform": true}));
    p.reply(id, true, p.status.clone());
    assert_eq!(p.app.focus(), Some("settings/built"));
    p.down_to("settings/left");
    p.press("a");
    let (id, name, args) = p.call();
    assert_eq!(
        (name.as_str(), &args),
        ("ssr.set_platform", &json!([false]))
    );
    p.status = with(json!({"platform": false}));
    p.reply(id, true, p.status.clone());
    assert_eq!(p.app.focus(), Some("settings/left"));
    p.shot("settings_platform");
}

#[test]
fn the_right_stick_scrolls_until_its_let_go() {
    let mut p = Phone::new(status());
    let push = |p: &mut Phone, v: f64| {
        p.app.message(
            p.now,
            &json!({"t": "event", "name": "ssr.stick", "v": v}),
            &p.canvas.fonts,
        );
    };
    push(&mut p, 1.0);
    p.pass(0.25);
    let there = p.app.scroll();
    assert!((60.0..180.0).contains(&there), "{there}");
    p.pass(1.5); // no more updates: it stops by itself
    let stopped = p.app.scroll();
    p.pass(0.5);
    assert_eq!(p.app.scroll(), stopped);
    for _ in 0..40 {
        push(&mut p, -1.0);
        p.pass(0.1);
    }
    assert_eq!(p.app.scroll(), 0.0);
}

#[test]
fn a_page_that_didnt_change_isnt_drawn_again() {
    let mut p = Phone::new(with(json!({"unread": 0})));
    let first = p.shot("still");
    assert!(!p.app.draw(&mut p.canvas));
    p.pass(1.6); // the same status again
    assert_eq!(p.shot("still"), first);
}

#[test]
fn boat_registration_offers_optional_scuba_gear() {
    let boat_offer = json!({
        "title": "Nagasaki Dinghy", "category": "Boats", "ok": true, "fee": 9500, "lot": "Portwatch Marina",
        "boat": {"feet": 19, "per_foot": 500},
        "scuba": {"part": 575271387, "price": 1500, "swaps": true}
    });
    let mut p = Phone::new(with(json!({"current": boat_offer})));
    p.shot("home_boat_scuba");
    p.press("a");
    let sheet = p.app.asking().unwrap();
    assert_eq!(sheet.shown_amount(), Some(9500.0));
    let extra = sheet.extra.as_ref().unwrap();
    assert_eq!(extra.title, "Add scuba gear, $1,500");
    assert_eq!(
        extra.detail,
        "On deck, ready to dive. Replaces the cargo on board now."
    );
    assert!(!extra.checked);
    assert_eq!(p.app.focus(), Some("sheet/yes"));
    p.shot("sheet_scuba_off");

    // move up to the checkbox, tick it, confirm the bill updates, then register with scuba
    p.press("up");
    assert_eq!(p.app.focus(), Some("sheet/opt"));
    p.press("a");
    assert!(p.app.asking().unwrap().extra.as_ref().unwrap().checked);
    assert_eq!(p.app.asking().unwrap().shown_amount(), Some(11000.0));
    p.shot("sheet_scuba_on");
    p.press("down");
    assert_eq!(p.app.focus(), Some("sheet/no"));
    p.press("right a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.register", &json!(["scuba"])));
    p.reply(
        id,
        true,
        with(json!({"current": {"title": "Nagasaki Dinghy", "registered": 9}})),
    );
    assert_eq!(
        p.app.toast(),
        Some("Registered, with scuba gear on deck. Tie it up in a free slip to keep it there.")
    );
    let (_, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("notify", &json!(["Registered."])));
}

#[test]
fn adding_scuba_gear_from_a_boats_page() {
    let mut p = Phone::new(status());
    p.down_to("home/car/3");
    p.press("a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Car), Some("car/scuba"))
    );
    p.shot("car_boat_scuba");
    p.press("a");
    let sheet = p.app.asking().unwrap();
    assert_eq!(sheet.kicker, "Sunshine Marine");
    assert_eq!(sheet.title, "Scuba gear for the Nagasaki Dinghy?");
    assert_eq!(
        sheet.detail,
        "On deck, ready to dive. You have to be at the boat."
    );
    assert_eq!(sheet.shown_amount(), Some(1500.0));
    assert_eq!(sheet.yes, "Pay & Add");
    p.press("a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.add_scuba", &json!([3])));
    let mut all = cars();
    all[2][18] = "has".into();
    p.status = with(json!({"cars": pack(&all)}));
    p.reply(id, true, p.status.clone());
    assert_eq!(p.app.toast(), Some("Scuba gear is going on deck."));
    let (_, name, args) = p.call();
    assert_eq!(
        (name.as_str(), &args),
        ("notify", &json!(["Scuba gear is going on deck."]))
    );
    assert_eq!(
        p.app.focus(),
        Some("car/cancel"),
        "button disappears once fitted"
    );

    // swap warns about replacing cargo; wrecked or coming hides the button
    let mut all = cars();
    all[2][18] = "swap".into();
    let mut p = Phone::new(with(json!({"cars": pack(&all)})));
    p.down_to("home/car/3");
    p.press("a a");
    assert_eq!(
        p.app.asking().unwrap().detail,
        "On deck, ready to dive. You have to be at the boat. Replaces the cargo on board now."
    );

    let mut all = cars();
    all[2][5] = "wrecked".into();
    let mut p = Phone::new(with(json!({"cars": pack(&all)})));
    p.down_to("home/car/3");
    p.press("a");
    assert_eq!(p.app.focus(), Some("car/gps"));
    p.press("down");
    assert_eq!(p.app.focus(), Some("car/cancel"), "hidden while wrecked");
}

/// Two more parked on the marina's lot than Home lists by itself, and one out.
fn many_cars() -> Value {
    let base = cars()[0].clone();
    let car = |id: u32, title: &str, category: &str, lot: &str, slot: u32| {
        let mut c = base.clone();
        c[0] = id.into();
        c[1] = title.into();
        c[2] = category.into();
        c[8] = lot.into();
        c[9] = slot.into();
        c[10] = format!("Space {slot}").into();
        c
    };
    let mut out = car(12, "Vapid 9", "Muscle", "ocean", 2);
    out[4] = false.into();
    out[5] = "out".into();
    out[6] = 900.into();
    json!([
        car(10, "Vapid 10", "Muscle", "ocean", 1),
        car(11, "9F Cabrio", "Sports", "ocean", 3),
        out,
        car(13, "Bravado Banshee", "Sports", "marina", 2),
        car(14, "Annis Elegy", "Sports", "marina", 1),
        car(15, "BF Club", "", "ocean", 4),
    ])
}

#[test]
fn a_big_collection_is_sorted_on_a_page_of_its_own() {
    let mut p = Phone::new(with(json!({"cars": pack(&many_cars()), "current": null})));
    assert_eq!(
        p.app.focus(),
        Some("home/car/12"),
        "only the one that's out"
    );
    p.press("down");
    assert_eq!(p.app.focus(), Some("home/lot/ocean"));
    p.shot("home_many");
    p.press("down");
    assert_eq!(p.app.focus(), Some("home/all"));
    p.press("a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::All), Some("all/car/10")),
        "the first vehicle, not the sorting"
    );
    p.shot("all_lot");
    // left and right go from lot to lot, left to the top of this one first
    p.press("right");
    assert_eq!(p.app.focus(), Some("all/car/14"));
    p.press("down");
    assert_eq!(p.app.focus(), Some("all/car/13"));
    p.press("left");
    assert_eq!(p.app.focus(), Some("all/car/14"));
    p.press("left");
    assert_eq!(p.app.focus(), Some("all/car/10"));
    p.press("left");
    assert_eq!(p.app.focus(), Some("all/car/10"), "nothing before it");
    // up enters the sorting at what's chosen
    p.press("up");
    assert_eq!(p.app.focus(), Some("all/sort/lot"));
    p.press("right a");
    assert_eq!(p.app.focus(), Some("all/sort/name"));
    p.shot("all_name");
    let order: Vec<String> = (0..6)
        .map(|_| {
            p.press("down");
            p.app.focus().unwrap().to_owned()
        })
        .collect();
    assert_eq!(
        order,
        [11, 14, 15, 13, 12, 10].map(|id| format!("all/car/{id}")),
        "numbers first, then A, B, B, and Vapid 9 before Vapid 10"
    );
    p.press(&"up ".repeat(6));
    assert_eq!(p.app.focus(), Some("all/sort/name"));
    p.press("right a down");
    assert_eq!(p.app.focus(), Some("all/car/12"), "Muscle first");
    p.shot("all_type");
    p.press("up right a down");
    assert_eq!(p.app.focus(), Some("all/car/15"));
    p.shot("all_new");
    // the sorting stays while the app is open, and back finds the vehicle again
    p.press("a b");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::All), Some("all/car/15"))
    );
    p.press("b a");
    assert_eq!(p.app.focus(), Some("all/car/15"));

    let mut all = many_cars();
    all[2][4] = true.into();
    all[2][5] = "parked".into();
    let mut p = Phone::new(with(json!({"cars": pack(&all), "current": null})));
    assert_eq!(p.app.focus(), Some("home/lot/ocean"));
    p.shot("home_all_parked");
}

#[test]
fn lots_are_side_by_side() {
    let mut all = lots();
    for lot in all.as_array_mut().unwrap() {
        lot["owned"] = true.into();
    }
    let mut p = Phone::new(with(json!({"lots": pack(&all)})));
    p.down_to("home/lot/ocean");
    let row = p.app.scroll();
    p.press("right right");
    assert_eq!(p.app.focus(), Some("home/lot/field"));
    p.shot("home_lots");
    p.press("right right right");
    assert_eq!(p.app.focus(), Some("home/lot/keys"), "the last one");
    assert_eq!(p.app.scroll(), row, "the page itself stays");
    p.press("left down");
    assert_eq!(p.app.focus(), Some("home/market"), "down leaves the row");
    p.press("up");
    assert_eq!(p.app.focus(), Some("home/lot/field"), "back where it was");
    p.press("a b");
    assert_eq!(p.app.focus(), Some("home/lot/field"));
}

#[test]
fn vehicles_that_come_ahead_of_their_status() {
    let event = |at: &str, i: u32, text: Value| json!({"t": "event", "name": "ssr.cars", "v": {"at": at, "i": i, "of": 2, "text": text}});
    let text = cars().to_string();
    let half = text.len() / 2;
    let mut s = with(json!({"cars": null, "cars_at": "5-1", "cars_of": 2, "current": null}));
    let mut p = Phone::new(s.clone());
    assert_eq!(p.app.screen(), None, "it waits for them");
    for (i, part) in [(2, &text[half..]), (1, &text[..half])] {
        let m = event("5-1", i, json!([part]));
        p.app.message(p.now, &m, &p.canvas.fonts);
    }
    assert_eq!(p.app.focus(), Some("home/car/3"));
    // the next ones, in time for their status
    let mut fewer = cars();
    fewer.as_array_mut().unwrap().truncate(1);
    for (i, part) in [(1, fewer.to_string()), (2, String::new())] {
        let m = event("5-2", i, json!([part]));
        p.app.message(p.now, &m, &p.canvas.fonts);
    }
    s["cars_at"] = "5-2".into();
    p.status = s;
    p.pass(1.6);
    assert_eq!(p.app.focus(), Some("home/car/1"));
}

fn moves() -> Value {
    json!([
        {"lot": "marina", "here": false, "miles": 5.9, "total": 900, "free": false,
         "spaces": [{"i": 2, "name": "Slip 2"}]},
        {"lot": "ocean", "here": true, "miles": 0, "total": 0, "free": false,
         "spaces": [{"i": 2, "name": "Space 2"}, {"i": 3, "name": "Space 3"}]},
    ])
}

#[test]
fn moving_to_another_space() {
    let mut p = Phone::new(status());
    p.down_to("home/car/1");
    p.press("a");
    p.down_to("car/move");
    p.shot("car_move");
    p.press("a");
    assert_eq!((p.app.screen(), p.app.focus()), (Some(Screen::Move), None));
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.moves", &json!([1])));
    p.pass(2.0);
    assert!(p.calls.is_empty(), "asked once");
    p.reply(id, true, pack(&moves()));
    assert_eq!(p.app.focus(), Some("move/marina"));
    p.shot("move");
    // one space it fits: asked at once
    p.press("a");
    let sheet = p.app.asking().unwrap();
    assert_eq!(sheet.title, "Move the Vapid Dominator?");
    assert_eq!(
        sheet.detail,
        "From Ocean Beach Lot, Space 1, to Portwatch Marina, Slip 2. That's where it's kept from now on."
    );
    assert_eq!(sheet.shown_amount(), Some(900.0));
    p.shot("move_sheet");
    p.press("b down a");
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::MoveTo), Some("moveto/0"))
    );
    p.shot("move_to");
    p.press("down a a");
    let (id, name, args) = p.call();
    assert_eq!(
        (name.as_str(), &args),
        ("ssr.move", &json!([1, "ocean", 3, 0, false]))
    );
    // refused: it says so and asks anew where it can go
    p.reply(id, false, "Something's parked on Space 3.".into());
    assert_eq!(p.app.toast(), Some("Something's parked on Space 3."));
    let (id, name, _) = p.call();
    assert_eq!(name, "ssr.moves");
    p.reply(id, true, pack(&moves()));
    assert_eq!(p.app.screen(), Some(Screen::MoveTo));
    p.press("a a");
    let (id, ..) = p.call();
    let mut all = cars();
    all[0][9] = 3.into();
    all[0][10] = "Space 3".into();
    p.status = with(json!({"cars": pack(&all)}));
    p.reply(id, true, p.status.clone());
    assert_eq!(
        (p.app.screen(), p.app.focus()),
        (Some(Screen::Car), Some("car/move")),
        "back on its page"
    );
    assert_eq!(
        p.app.toast(),
        Some("Vapid Dominator is now kept at Ocean Beach Lot.")
    );
    let (_, name, args) = p.call();
    assert_eq!(
        (name.as_str(), &args),
        ("notify", &json!(["Vehicle moved."]))
    );
    p.press("b");
    assert_eq!(p.app.screen(), Some(Screen::Home));

    // nowhere to go, no answer, and a vehicle that's driven off meanwhile
    p.press("a a");
    p.calls.clear();
    let mut p = Phone::new(status());
    p.down_to("home/car/1");
    p.press("a");
    p.down_to("car/move");
    p.press("a");
    let (id, ..) = p.call();
    p.reply(id, true, json!([]));
    p.shot("move_none");
    p.press("b a");
    let (id, ..) = p.call();
    p.reply(id, false, "No such vehicle.".into());
    assert_eq!(p.app.screen(), Some(Screen::Car));
    p.press("a");
    p.call();
    let mut all = cars();
    all[0][5] = "with_you".into();
    all[0][4] = false.into();
    p.status = with(json!({"cars": pack(&all)}));
    p.pass(1.6);
    assert_eq!(p.app.screen(), Some(Screen::Car));
}

/// Upstream's words, as `tools/release.py lib` fetched them.
fn words(code: &str) -> Value {
    let file = format!("{APP}/lang/{code}.json");
    let text = std::fs::read(&file).expect("the languages: python3 tools/release.py lib");
    serde_json::from_slice(&text).unwrap()
}

#[test]
fn it_speaks_the_scripts_language() {
    for code in ["fr", "es", "zh"] {
        let words = words(code);
        let said = |english: &str| words[english].as_str().unwrap().to_owned();
        let own = json!({"lang": code, "lang_choice": "auto", "lang_game": code});
        let mut p = Phone::new(with(own.clone()));
        p.shot(&format!("{code}_home"));
        p.press("a");
        let sheet = p.app.asking().unwrap();
        assert_eq!(sheet.kicker, said("Sunshine Registry"));
        assert_ne!(sheet.kicker, "Sunshine Registry");
        assert_eq!(
            sheet.title,
            said("Register the {car}?").replace("{car}", "Grotti Cheetah")
        );
        p.shot(&format!("{code}_sheet"));
        p.press("b");
        for (key, name) in [
            ("home/car/4", "car"),
            ("home/lot/ocean", "lot"),
            ("home/market", "market"),
            ("home/mail", "mail"),
            ("home/spend", "spend"),
            ("home/tools", "about"),
        ] {
            p.down_to(key);
            p.shot(&format!("{code}_home_{name}"));
            p.press("a");
            p.shot(&format!("{code}_{name}"));
            p.press("b");
        }
        let mut p = Phone::new(with(
            json!({"lang": code, "llc": false, "current": null, "cars": pack(&many_cars())}),
        ));
        p.down_to("home/all");
        p.press("a up right right a");
        p.shot(&format!("{code}_all"));
        p.press("b");
        p.down_to("home/letter");
        p.press("a");
        p.shot(&format!("{code}_letter"));

        // back to English while it's open
        p.status = status();
        p.status["lang"] = "en".into();
        p.press("b");
        p.pass(1.6);
        p.press(&"up ".repeat(12));
        p.press("a");
        assert_eq!(p.app.asking().unwrap().kicker, "Sunshine Registry");
    }
}

/// Every letter upstream's Chinese uses, the app's and what Marv and the lots say, is in the fonts.
#[test]
fn the_fonts_have_the_chinese() {
    let texts = [
        format!("{APP}/lang/zh.json"),
        "scripts/lib/real_garages_lang_zh.luau".to_owned(),
    ];
    let fonts = Canvas::new(None).fonts;
    for file in texts {
        let text =
            std::fs::read_to_string(&file).expect("the languages: python3 tools/release.py lib");
        let lacking: std::collections::BTreeSet<char> = text
            .chars()
            .filter(|c| !c.is_control() && !fonts.has(*c))
            .collect();
        assert!(lacking.is_empty(), "{file}: {lacking:?}");
    }
}

#[test]
fn settings_chooses_the_language() {
    let mut p = Phone::new(with(
        json!({"lang": "fr", "lang_choice": "fr", "lang_game": false}),
    ));
    p.down_to("home/settings");
    p.press("a");
    p.down_to("settings/lang-auto");
    p.down_to("settings/lang-fr");
    p.shot("settings_language");
    p.press("down a");
    let (id, name, args) = p.call();
    assert_eq!((name.as_str(), &args), ("ssr.set_language", &json!(["es"])));
    p.status = with(json!({"lang": "es", "lang_choice": "es", "lang_game": false}));
    p.reply(id, true, p.status.clone());
    assert_eq!(p.app.focus(), Some("settings/lang-es"));
    p.shot("settings_language_es");
}

#[test]
fn a_language_it_hasnt_got_stays_english() {
    let mut canvas = Canvas::new(None);
    let mut app = App::new(0.0, 1, APP.into());
    app.tick(0.0, &canvas.fonts);
    let asked = app.take_messages();
    let id = asked.iter().find(|m| m["fn"] == "ssr.status").unwrap()["id"].clone();
    let m = json!({"t": "reply", "id": id, "ok": true, "v": with(json!({"lang": "de"}))});
    app.message(0.1, &m, &canvas.fonts);
    assert_eq!(app.screen(), Some(Screen::Home));
    let logs = app.take_logs();
    assert!(
        logs.len() == 1 && logs[0].starts_with("no words for de"),
        "{logs:?}"
    );
    app.message(0.2, &json!({"t": "pad", "b": "a"}), &canvas.fonts);
    assert_eq!(app.asking().unwrap().yes, "Pay & Register");
    assert!(app.draw(&mut canvas));
}

/// The title's pictures: one of the Dominator, all pink.
fn title_pictures(model: &str) -> Option<Pixels> {
    let pink = [255, 0, 200, 255].repeat(64 * 36);
    (model == "dominator").then_some(Pixels {
        wide: 64,
        high: 36,
        data: pink,
    })
}

#[test]
fn lots_and_vehicles_have_their_pictures() {
    let mut fields = car_fields();
    fields.as_array_mut().unwrap().push("pic".into());
    let mut all = cars();
    for (car, pic) in all
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip(["dominator", "../x", "dinghy"])
    {
        car.as_array_mut().unwrap().push(pic.into());
    }
    let mut places = lots();
    places[0]["id"] = "oceanbeach".into();
    for car in all.as_array_mut().unwrap() {
        if car[8] == "ocean" {
            car[8] = "oceanbeach".into();
        }
    }
    let extra = json!({"cars": pack(&all), "car_fields": fields, "lots": pack(&places)});
    let mut p = Phone::new(with(extra));
    let lots = std::path::Path::new(APP).join("lots");
    let pictures = Pictures::start(lots, title_pictures).unwrap();
    let canvas = std::mem::replace(&mut p.canvas, Canvas::new(None));
    p.canvas = canvas.with_pictures(pictures);
    // draws until nothing more comes
    let settle = |p: &mut Phone, name: &str| {
        let first = p.shot(name);
        for _ in 0..100 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            p.app.draw(&mut p.canvas);
        }
        assert!(!p.app.draw(&mut p.canvas), "{name}: drawn without need");
        (first, p.shot(name))
    };
    let pink = |shot: &[u8]| {
        let near = |p: &&[u8; 4]| p[0] > 250 && p[1] < 5 && p[2].abs_diff(200) < 3;
        shot.as_chunks::<4>().0.iter().filter(near).count()
    };
    p.press("b");
    p.down_to("home/car/1");
    let (first, then) = settle(&mut p, "pictures_home");
    assert_eq!(pink(&first), 0);
    let small = pink(&then);
    assert!((12_000..=148 * 92).contains(&small), "{small}");
    p.press("a");
    assert_eq!(p.app.screen(), Some(Screen::Car));
    let big = pink(&settle(&mut p, "pictures_car").1);
    // a little of it is under the header
    assert!((150_000..=626 * 300).contains(&big), "{big}");
    p.press("b");
    p.down_to("home/lot/oceanbeach");
    let (drawing, photo) = settle(&mut p, "pictures_lots");
    let shots = drawing.iter().zip(&photo);
    let changed = shots.filter(|(a, b)| a != b).count();
    assert!(changed > 100_000, "{changed}");
}
