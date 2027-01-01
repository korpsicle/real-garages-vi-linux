//! The Sunshine app: its screens, the d-pad's focus, the questions it asks and the calls it makes to the main script.
//! Upstream runs this as a web page (index.html on phone-kit's page side, by dazacode); the messages are the same.
//! Times are seconds on any steady clock.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde_json::{Value, json};

use super::canvas::{Canvas, Fonts, Op, PAGE_H, PAGE_W, Rect};
use super::status::{Destination, Offer, Parcel, Status};
use super::text::{dollars, number, price, spaces_line};
use super::view::{self, Extra, HEADER, Item, LANE_EDGE, Page, Sort};
use super::words::{self, Words, t, tr};

pub const VERSION: &str = "0.35.0";
const NAME: &str = "korpsicle/real-garages-vi";
const POLL_S: f64 = 1.5;
/// How long a call may wait for its answer.
const CALL_S: f64 = 5.0;
const TOAST_S: f64 = 3.5;
/// The title's own notice shows about this many characters.
const NOTICE_MAX: usize = 40;

const STICK_PX_S: f32 = 700.0;
/// The stick's updates stopped: it was let go.
const STICK_S: f64 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Closed,
    Letter,
    Home,
    /// Every vehicle, sorted.
    All,
    Market,
    Lot,
    Car,
    /// Moving a vehicle: which lot, then which space.
    Move,
    MoveTo,
    Spend,
    Thread,
    Settings,
    Tools,
}

/// An optional extra on a confirm sheet (off until ticked); when ticked, its price is added to the bill and its deal runs instead.
#[derive(Clone, Debug, PartialEq)]
pub struct SheetExtra {
    pub title: String,
    pub detail: String,
    pub amount: f64,
    pub checked: bool,
    deal: Deal,
}

/// A question over the page, and what a yes does.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub kicker: String,
    pub title: String,
    pub detail: String,
    pub amount: Option<f64>,
    pub yes: String,
    pub danger: bool,
    pub extra: Option<SheetExtra>,
    deal: Deal,
}

impl Sheet {
    /// Total shown on the sheet, including the optional extra when ticked.
    pub fn shown_amount(&self) -> Option<f64> {
        self.amount.map(|base| {
            base + self
                .extra
                .as_ref()
                .filter(|e| e.checked)
                .map_or(0.0, |e| e.amount)
        })
    }
}

#[cfg(test)]
impl Sheet {
    pub(crate) fn test_default() -> Self {
        Self {
            kicker: String::new(),
            title: String::new(),
            detail: String::new(),
            amount: None,
            yes: String::new(),
            danger: false,
            extra: None,
            deal: Deal::default(),
        }
    }

    pub(crate) fn test_extra(title: &str, detail: &str, amount: f64, checked: bool) -> SheetExtra {
        SheetExtra {
            title: title.to_owned(),
            detail: detail.to_owned(),
            amount,
            checked,
            deal: Deal::default(),
        }
    }
}

/// A call that changes something, with what's said when it went through.
#[derive(Clone, Debug, Default, PartialEq)]
struct Deal {
    call: &'static str,
    args: Vec<Value>,
    /// The app's own line.
    done: Option<String>,
    /// The title's notice; without one, a short `done` goes there too.
    note: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Up,
    Down,
    Left,
    Right,
}

enum Waiting {
    Status,
    Version,
    ReadAll,
    Notice,
    /// Where a vehicle can go: which one, and where it stood when that was asked.
    Moves(String),
    Deal(Deal),
}

const MOVE: &str = "ssr.move";

struct Call {
    name: &'static str,
    until: f64,
    what: Waiting,
}

/// What had the focus in a lane last, and how far along it is.
#[derive(Default)]
struct Lane {
    last: Option<String>,
    scroll: f32,
}

#[derive(Default)]
struct Stick {
    want: f32,
    now: f32,
    at: f64,
}

pub struct App {
    /// The screens behind this one and this one, as upstream's page keeps them in its address: "home", "car/3".
    route: Vec<String>,
    status: Option<Status>,
    /// The script answered, or didn't, at least once: nothing but the bar shows before.
    answered: bool,
    screen: Option<Screen>,
    page: Page,
    focus: Option<String>,
    /// Where the focus starts: what had it when this screen was last left, else its first button.
    start: Option<String>,
    last_focus: HashMap<String, String>,
    lanes: HashMap<&'static str, Lane>,
    scroll: f32,
    stick: Stick,
    sheet: Option<(Sheet, Page)>,
    toast: Option<(String, bool, f64)>,
    calls: HashMap<u64, Call>,
    next_call: u64,
    next_poll: f64,
    last_tick: f64,
    about: String,
    new_messages: HashSet<String>,
    /// The vehicles, which come ahead of their status, and a status that was here before all of them.
    parcel: Parcel,
    /// The app's own folder, with the other languages' words, and the language it speaks now.
    folder: PathBuf,
    lang: String,
    held: Option<Value>,
    sort: Sort,
    /// Where the vehicle on the Move page can go, and what was asked for that.
    moves: Option<Vec<Destination>>,
    moves_asked: Option<String>,
    out: Vec<Value>,
    logs: Vec<String>,
    stale: bool,
}

impl App {
    /// `first_call`: the number its first call gets, so that a late answer to the app's last run isn't taken for one.
    /// `folder`: where the app's own files are.
    pub fn new(now: f64, first_call: u64, folder: PathBuf) -> Self {
        words::speak(Words::new());
        let mut app = Self {
            route: vec!["home".to_owned()],
            status: None,
            answered: false,
            screen: None,
            page: Page {
                height: PAGE_H,
                ..Page::default()
            },
            focus: None,
            start: None,
            last_focus: HashMap::new(),
            lanes: HashMap::new(),
            scroll: 0.0,
            stick: Stick::default(),
            sheet: None,
            toast: None,
            calls: HashMap::new(),
            next_call: first_call,
            next_poll: now,
            last_tick: now,
            about: format!("{NAME} v{VERSION}"),
            new_messages: HashSet::new(),
            parcel: Parcel::default(),
            folder,
            lang: "en".to_owned(),
            held: None,
            sort: Sort::Lot,
            moves: None,
            moves_asked: None,
            out: Vec::new(),
            logs: Vec::new(),
            stale: true,
        };
        app.call(now, "ssr.version", Vec::new(), Waiting::Version);
        app
    }

    pub fn next_call(&self) -> u64 {
        self.next_call
    }

    /// The messages for the game's side since the last time.
    pub fn take_messages(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.out)
    }

    pub fn take_logs(&mut self) -> Vec<String> {
        std::mem::take(&mut self.logs)
    }

    pub fn screen(&self) -> Option<Screen> {
        self.screen
    }

    pub fn focus(&self) -> Option<&str> {
        self.focus.as_deref()
    }

    pub fn asking(&self) -> Option<&Sheet> {
        self.sheet.as_ref().map(|s| &s.0)
    }

    pub fn toast(&self) -> Option<&str> {
        self.toast.as_ref().map(|t| t.0.as_str())
    }

    pub fn scroll(&self) -> f32 {
        self.scroll
    }

    // ---- calls ----------------------------------------------------------------------------------------------------

    fn call(&mut self, now: f64, name: &'static str, args: Vec<Value>, what: Waiting) {
        let id = self.next_call;
        self.next_call += 1;
        self.calls.insert(
            id,
            Call {
                name,
                until: now + CALL_S,
                what,
            },
        );
        self.out
            .push(json!({"t": "call", "id": id, "fn": name, "args": args}));
    }

    fn deal(&mut self, now: f64, deal: Deal) {
        self.call(now, deal.call, deal.args.clone(), Waiting::Deal(deal));
    }

    fn leave(&mut self) {
        self.out.push(json!({"t": "exit"}));
    }

    fn say(&mut self, now: f64, text: String, bad: bool) {
        self.toast = Some((text, bad, now + TOAST_S));
        self.stale = true;
    }

    fn answer(&mut self, now: f64, call: Call, answer: Result<Value, String>, fonts: &Fonts) {
        match (call.what, answer) {
            (Waiting::Status, Ok(v)) => {
                if let Err(e) = self.take(now, &v, fonts) {
                    self.logs.push(format!("a status that can't be read: {e}"));
                }
            }
            // only a call that fails means the script is gone
            (Waiting::Status, Err(_)) => {
                self.status = None;
                self.answered = true;
                self.refresh(now, fonts);
            }
            (Waiting::Version, answer) => {
                let about = format!("{NAME} v{VERSION}");
                self.about = match answer {
                    Ok(Value::String(v)) if v == VERSION => about,
                    Ok(Value::String(v)) => format!("{about} · {}", t("script v{n}", &[("n", &v)])),
                    _ => format!("{about} · {}", tr("script not running")),
                };
                self.refresh(now, fonts);
            }
            (Waiting::ReadAll, Ok(v)) => {
                if let Err(e) = self.take(now, &v, fonts) {
                    self.logs.push(format!("a status that can't be read: {e}"));
                }
            }
            (Waiting::ReadAll | Waiting::Notice, _) => {}
            (Waiting::Moves(asked), answer) => {
                if self.moves_asked.as_ref() != Some(&asked) {
                    return; // for a page that isn't open any more
                }
                match answer.and_then(|v| Destination::read(&v)) {
                    Ok(moves) => {
                        self.moves = Some(moves);
                        self.refresh(now, fonts);
                    }
                    Err(why) => {
                        self.say(now, why, true);
                        self.leave_move();
                        self.refresh(now, fonts);
                    }
                }
            }
            (Waiting::Deal(deal), Ok(v)) => {
                if deal.call == MOVE {
                    self.leave_move();
                }
                if let Err(e) = self.take(now, &v, fonts) {
                    self.say(now, e, true);
                    return;
                }
                let short = deal
                    .done
                    .clone()
                    .filter(|d| d.chars().count() <= NOTICE_MAX);
                if let Some(done) = deal.done {
                    self.say(now, done, false);
                }
                if let Some(note) = deal.note.or(short) {
                    self.call(now, "notify", vec![note.into()], Waiting::Notice);
                }
            }
            (Waiting::Deal(deal), Err(why)) => {
                self.say(now, why, true);
                if deal.call == MOVE {
                    self.moves_asked = None; // what it can do may have changed
                    self.refresh(now, fonts);
                }
            }
        }
    }

    /// Back to the vehicle's own page.
    fn leave_move(&mut self) {
        while self.route.len() > 1 && self.here().0 == "move" {
            self.route.pop();
            self.scroll = 0.0;
        }
        self.moves_asked = None;
    }

    /// Says everything in the script's language from here on.
    fn speak(&mut self) {
        let Some(code) = self.status.as_ref().map(|s| s.lang.as_str()) else {
            return;
        };
        if code.is_empty() || code == self.lang {
            return;
        }
        self.lang = code.to_owned();
        let words = if code == "en" {
            Ok(Words::new())
        } else {
            words::load(&self.folder, code)
        };
        words::speak(words.unwrap_or_else(|why| {
            self.logs.push(why);
            Words::new()
        }));
        self.stale = true;
    }

    fn take(&mut self, now: f64, v: &Value, fonts: &Fonts) -> Result<(), String> {
        self.held = None;
        let Some(whole) = self.parcel.fill(v) else {
            self.held = Some(v.clone());
            return Ok(());
        };
        self.status = Status::read(&whole)?;
        self.speak();
        self.answered = true;
        self.refresh(now, fonts);
        Ok(())
    }

    // ---- messages and time ------------------------------------------------------------------------------------------

    /// A message from the game's side: a button, an answer, or an event.
    pub fn message(&mut self, now: f64, m: &Value, fonts: &Fonts) {
        match m["t"].as_str().unwrap_or_default() {
            "pad" => self.pad(now, m["b"].as_str().unwrap_or_default(), fonts),
            "reply" => {
                // a Luau number may arrive as 3.0
                let id = m["id"].as_f64().filter(|id| *id >= 0.0).map(|id| id as u64);
                let Some(call) = id.and_then(|id| self.calls.remove(&id)) else {
                    return;
                };
                let answer = if m["ok"].as_bool() == Some(true) {
                    Ok(m["v"].clone())
                } else {
                    Err(m["v"]
                        .as_str()
                        .filter(|v| !v.is_empty())
                        .unwrap_or("failed")
                        .to_owned())
                };
                self.answer(now, call, answer, fonts);
            }
            "event" if m["name"] == "ssr.stick" => {
                if let Some(v) = m["v"].as_f64() {
                    self.stick.want = v.clamp(-1.0, 1.0) as f32;
                    self.stick.at = now;
                }
            }
            "event" if m["name"] == "ssr.cars" => {
                self.parcel.add(&m["v"]);
                if let Some(held) = self.held.take()
                    && let Err(e) = self.take(now, &held, fonts)
                {
                    self.logs.push(format!("a status that can't be read: {e}"));
                }
            }
            _ => {}
        }
    }

    /// Lets time pass: asks for the status, gives up on calls, scrolls.
    pub fn tick(&mut self, now: f64, fonts: &Fonts) {
        let dt = (now - self.last_tick).clamp(0.0, 0.05) as f32;
        self.last_tick = now;
        if now >= self.next_poll {
            self.next_poll = now + POLL_S;
            self.call(now, "ssr.status", Vec::new(), Waiting::Status);
        }
        let mut late: Vec<u64> = self
            .calls
            .iter()
            .filter(|(_, c)| now >= c.until)
            .map(|(id, _)| *id)
            .collect();
        late.sort_unstable();
        for id in late {
            if let Some(call) = self.calls.remove(&id) {
                let why = format!("{}: no answer from the game", call.name);
                self.answer(now, call, Err(why), fonts);
            }
        }
        if self.toast.as_ref().is_some_and(|t| now >= t.2) {
            self.toast = None;
            self.stale = true;
        }
        if now - self.stick.at > STICK_S {
            self.stick.want = 0.0;
        }
        self.stick.now += (self.stick.want - self.stick.now) * (dt * 12.0).min(1.0);
        if self.stick.want == 0.0 && self.stick.now.abs() < 0.01 {
            self.stick.now = 0.0;
        } else {
            self.scroll_to(self.scroll + self.stick.now * STICK_PX_S * dt);
        }
    }

    // ---- screens ----------------------------------------------------------------------------------------------------

    /// The screen's name and what it's about.
    fn here(&self) -> (&str, &str) {
        let (name, id, _) = self.place();
        (name, id)
    }

    /// The same, and what was picked on it: "move/3/ocean" is moving vehicle 3 to a space on that lot.
    fn place(&self) -> (&str, &str, Option<&str>) {
        let route = self.route.last().map_or("home", String::as_str);
        let mut parts = route.splitn(3, '/');
        let name = parts.next().unwrap_or("home");
        (name, parts.next().unwrap_or(""), parts.next())
    }

    /// The name this screen's last focus is kept under.
    fn focus_name(&self) -> String {
        let (name, _, sub) = self.place();
        format!("{name}{}", if sub.is_some() { "/to" } else { "" })
    }

    fn go(&mut self, now: f64, to: &str, fonts: &Fonts) {
        if self.route.last().is_some_and(|r| r == to) {
            return;
        }
        self.route.push(to.to_owned());
        self.scroll = 0.0;
        self.refresh(now, fonts);
    }

    /// The screen this route shows with what the script said; `None` when its vehicle or lot is gone.
    fn screen_here(&self) -> Option<Screen> {
        let Some(s) = self.status.as_ref().filter(|s| s.open) else {
            return Some(Screen::Closed);
        };
        if !s.llc && !s.lots.iter().any(|l| l.owned) {
            return Some(Screen::Closed);
        }
        if let ("move", id, sub) = self.place() {
            s.car(id).filter(|c| c.shown_state() == "parked")?;
            let Some(lot) = sub else {
                return Some(Screen::Move);
            };
            let gone = self
                .moves
                .as_ref()
                .is_some_and(|all| !all.iter().any(|m| m.lot == lot));
            return (!gone).then_some(Screen::MoveTo);
        }
        match self.here() {
            ("all", _) => Some(Screen::All),
            ("letter", _) => Some(Screen::Letter),
            ("mail", _) => Some(Screen::Thread),
            ("market", _) => Some(Screen::Market),
            ("settings", _) => Some(Screen::Settings),
            ("tools", _) => Some(Screen::Tools),
            ("spend", _) => Some(Screen::Spend),
            ("car", id) => s.car(id).map(|_| Screen::Car),
            ("lot", id) => s.lot(id).map(|_| Screen::Lot),
            _ => Some(Screen::Home),
        }
    }

    /// Lays the screen out again after anything changed, and finds the focus its place.
    fn refresh(&mut self, now: f64, fonts: &Fonts) {
        self.stale = true;
        if !self.answered {
            return;
        }
        let screen = loop {
            if let Some(screen) = self.screen_here() {
                break screen;
            }
            // a vehicle or lot that's gone (cancelled, or a save loaded): back to the list
            self.route.pop();
            self.scroll = 0.0;
        };
        if screen == Screen::Thread {
            self.read_messages(now);
        }
        if matches!(screen, Screen::Move | Screen::MoveTo) {
            self.ask_moves(now);
        } else {
            // asked again each time: a free run may be gone, a space taken
            self.moves_asked = None;
            self.moves = None;
        }
        let entered = self.screen != Some(screen);
        self.screen = Some(screen);
        self.lay_out(fonts);
        if entered {
            let back = self
                .last_focus
                .get(&self.focus_name())
                .filter(|k| self.item(k).is_some())
                .cloned();
            self.start = back.or_else(|| {
                let items = &self.page.items;
                // the newest message in the conversation, the chosen option on Settings, else the first button
                if screen == Screen::Thread {
                    items.last().map(|i| i.key.clone())
                } else if screen == Screen::All {
                    // the first vehicle, not how they're sorted
                    items
                        .iter()
                        .find(|i| i.group.is_some())
                        .or_else(|| items.first())
                        .map(|i| i.key.clone())
                } else if screen == Screen::Settings {
                    let chosen = format!(
                        "settings/{}",
                        self.status.as_ref().map_or("all", Status::texts_choice)
                    );
                    self.item(&chosen)
                        .or_else(|| items.first())
                        .map(|i| i.key.clone())
                } else {
                    items.first().map(|i| i.key.clone())
                }
            });
        }
        if self.sheet.is_some() {
            self.lay_out_sheet(fonts);
        } else {
            self.settle(fonts);
        }
        self.scroll_to(self.scroll);
    }

    /// Gives the focus to the screen's start when what had it is gone.
    fn settle(&mut self, fonts: &Fonts) {
        if self.focus.as_ref().is_some_and(|k| self.item(k).is_some()) {
            return;
        }
        let start = self.start.clone().filter(|k| self.item(k).is_some());
        let to = start.or_else(|| self.page.items.first().map(|i| i.key.clone()));
        self.focus = None;
        if let Some(to) = to {
            self.focus_on(to, fonts);
        }
    }

    fn read_messages(&mut self, now: f64) {
        let Some(s) = &self.status else { return };
        if s.unread <= 0.0
            || self
                .calls
                .values()
                .any(|c| matches!(c.what, Waiting::ReadAll))
        {
            return;
        }
        self.new_messages
            .extend(s.messages.iter().filter(|m| !m.read).map(|m| m.id.clone()));
        self.call(now, "ssr.read_all", Vec::new(), Waiting::ReadAll);
    }

    /// Asks where the vehicle on this page can go, once for where it's kept now.
    fn ask_moves(&mut self, now: f64) {
        let moving = |c: &Call| matches!(&c.what, Waiting::Deal(d) if d.call == MOVE);
        if self.calls.values().any(moving) {
            return;
        }
        let Some(c) = self.status.as_ref().and_then(|s| s.car(self.here().1)) else {
            return;
        };
        let at = format!("{}:{}:{}", c.key, c.lot, c.slot);
        if self.moves_asked.as_ref() == Some(&at) {
            return;
        }
        let id = c.id.clone();
        self.moves_asked = Some(at.clone());
        self.moves = None;
        self.call(now, "ssr.moves", vec![id], Waiting::Moves(at));
    }

    fn lay_out(&mut self, fonts: &Fonts) {
        let Some(screen) = self.screen else { return };
        let (_, id, sub) = self.place();
        let along = |lane: &str| self.lanes.get(lane).map_or(0.0, |l| l.scroll);
        let extra = Extra {
            id,
            sub: sub.unwrap_or_default(),
            about: &self.about,
            new_messages: &self.new_messages,
            along: &along,
            sort: self.sort,
            moves: self.moves.as_deref(),
        };
        let focus = if self.sheet.is_none() {
            self.focus.as_deref()
        } else {
            None
        };
        self.page = view::page(fonts, screen, self.status.as_ref(), &extra, focus);
    }

    fn lay_out_sheet(&mut self, fonts: &Fonts) {
        let bank = self.bank();
        let cash = self.cash();
        if let Some((sheet, page)) = &mut self.sheet {
            *page = view::sheet(fonts, sheet, bank, cash, self.focus.as_deref());
        }
    }

    fn bank(&self) -> Option<f64> {
        self.status.as_ref().filter(|s| s.open)?.bank
    }

    fn cash(&self) -> Option<f64> {
        self.status.as_ref().filter(|s| s.open)?.cash
    }

    // ---- focus ------------------------------------------------------------------------------------------------------

    fn items(&self) -> &[Item] {
        self.sheet.as_ref().map_or(&self.page.items, |s| &s.1.items)
    }

    fn item(&self, key: &str) -> Option<&Item> {
        self.items().iter().find(|i| i.key == key)
    }

    fn focus_on(&mut self, key: String, fonts: &Fonts) {
        if self.sheet.is_none() {
            if let Some(item) = self.item(&key).cloned() {
                self.bring_into_view(&item);
                if let Some(lane) = item.lane {
                    self.bring_along(lane, &item);
                }
            }
            let name = self.focus_name();
            self.last_focus.insert(name, key.clone());
        }
        self.focus = Some(key);
        self.stale = true;
        if self.sheet.is_some() {
            self.lay_out_sheet(fonts);
        } else {
            self.lay_out(fonts);
        }
    }

    /// Moves a lane no further than it takes to show `item`, which has the focus in it now.
    fn bring_along(&mut self, lane: &'static str, item: &Item) {
        let Some(shown) = self.page.lanes.iter().find(|l| l.name == lane) else {
            return;
        };
        let (left, right) = (LANE_EDGE, PAGE_W - LANE_EDGE);
        let by = if item.rect.x < left {
            item.rect.x - left
        } else {
            (item.rect.right() - right).max(0.0)
        };
        let scroll = (shown.at + by).clamp(0.0, shown.most);
        let last = Some(item.key.clone());
        self.lanes.insert(lane, Lane { last, scroll });
    }

    /// Where up and down enter a lane: where you left it, else at what's chosen in it, else at its first.
    fn entrance(&self, lane: &str) -> Option<&str> {
        let inside = || self.items().iter().filter(|i| i.lane == Some(lane));
        let last = self.lanes.get(lane).and_then(|l| l.last.as_ref());
        inside()
            .find(|i| Some(&i.key) == last)
            .or_else(|| inside().find(|i| i.chosen))
            .or_else(|| inside().next())
            .map(|i| i.key.as_str())
    }

    /// Scrolls no further than it takes to show `item` clear of the bar and the edges.
    fn bring_into_view(&mut self, item: &Item) {
        let (top, bottom) = (HEADER + 13.0 + item.above, 14.0 + 14.0);
        let Rect { y, h, .. } = item.rect;
        let (above, below) = (y - top < self.scroll, y + h + bottom > self.scroll + PAGE_H);
        let fits = h + top + bottom <= PAGE_H;
        if above && below {
            return;
        }
        if (above && fits) || (below && !fits) {
            self.scroll_to(y - top);
        } else if above || below {
            self.scroll_to(y + h + bottom - PAGE_H);
        }
    }

    fn scroll_to(&mut self, y: f32) {
        let y = y.clamp(0.0, (self.page.height - PAGE_H).max(0.0));
        if y != self.scroll {
            self.scroll = y;
            self.stale = true;
        }
    }

    /// The nearest in a direction: along it, with the sideways offset counted double. Left and right stay in a lane (things
    /// side by side), go from group to group on a list of groups, and leave the lanes alone anywhere else. Up and down take
    /// a lane as one row as wide as the screen.
    fn step(&mut self, to: Way, fonts: &Fonts) {
        let page = match to {
            Way::Up => -120.0,
            Way::Down => 120.0,
            Way::Left | Way::Right => 0.0,
        };
        let Some(from) = self.focus.as_ref().and_then(|k| self.item(k)).cloned() else {
            if let Some(first) = self.items().first().map(|i| i.key.clone()) {
                self.focus_on(first, fonts);
            } else {
                self.scroll_to(self.scroll + page);
            }
            return;
        };
        let sideways = matches!(to, Way::Left | Way::Right);
        if sideways
            && from.lane.is_none()
            && let Some(group) = from.group
        {
            self.step_group(to == Way::Left, &from.key, group, fonts);
            return;
        }
        let (from_x, from_y) = from.rect.center();
        let mut best: Option<(f32, &Item)> = None;
        for item in self.items() {
            let (mut x, y) = item.rect.center();
            if sideways {
                if item.lane != from.lane {
                    continue;
                }
            } else if let Some(lane) = item.lane {
                if from.lane == Some(lane) || self.entrance(lane) != Some(&item.key) {
                    continue;
                }
                x = from_x;
            }
            let (dx, dy) = (x - from_x, y - from_y);
            let (ahead, side) = match to {
                Way::Up => (-dy, dx),
                Way::Down => (dy, dx),
                Way::Left => (-dx, dy),
                Way::Right => (dx, dy),
            };
            let score = ahead + side.abs() * 2.0;
            if ahead > 1.0 && best.is_none_or(|(b, _)| score < b) {
                best = Some((score, item));
            }
        }
        match best.map(|(_, i)| i.key.clone()) {
            Some(key) => self.focus_on(key, fonts),
            None if self.sheet.is_none() => self.scroll_to(self.scroll + page),
            None => {}
        }
    }

    /// To the group before or after; left goes to the top of this one first, as a music player does with a song.
    fn step_group(&mut self, left: bool, from: &str, group: usize, fonts: &Fonts) {
        let first = |group: usize| {
            let mut items = self.items().iter();
            items
                .find(|i| i.group == Some(group))
                .map(|i| i.key.clone())
        };
        if left
            && let Some(top) = first(group)
            && top != from
        {
            self.focus_on(top, fonts);
            return;
        }
        let to = if left {
            group.checked_sub(1)
        } else {
            Some(group + 1)
        };
        if let Some(to) = to
            && let Some(key) = first(to)
        {
            self.focus_on(key, fonts);
            // its heading at the top
            if let Some(top) = self.page.groups.get(to) {
                self.scroll_to(top - HEADER - 13.0);
            }
        }
    }

    fn pad(&mut self, now: f64, button: &str, fonts: &Fonts) {
        match button {
            "up" => self.step(Way::Up, fonts),
            "down" => self.step(Way::Down, fonts),
            "left" => self.step(Way::Left, fonts),
            "right" => self.step(Way::Right, fonts),
            "a" => {
                if let Some(key) = self.focus.clone().filter(|k| self.item(k).is_some()) {
                    self.press(now, &key, fonts);
                }
            }
            "b" => self.back(now, fonts),
            _ => {}
        }
    }

    fn back(&mut self, now: f64, fonts: &Fonts) {
        if self.sheet.is_some() {
            self.close_sheet(now, fonts);
        } else if self.route.len() > 1 {
            self.route.pop();
            self.scroll = 0.0;
            self.refresh(now, fonts);
        } else {
            self.leave();
        }
    }

    // ---- the question -------------------------------------------------------------------------------------------------

    fn ask(&mut self, sheet: Sheet, fonts: &Fonts) {
        // the focus comes back to what asked
        self.start.clone_from(&self.focus);
        let first = if sheet.danger {
            "sheet/no"
        } else {
            "sheet/yes"
        };
        self.sheet = Some((sheet, Page::default()));
        self.lay_out(fonts);
        self.focus_on(first.to_owned(), fonts);
    }

    fn close_sheet(&mut self, now: f64, fonts: &Fonts) -> Option<Deal> {
        let (sheet, _) = self.sheet.take()?;
        self.focus = None;
        self.refresh(now, fonts);
        Some(match sheet.extra {
            Some(extra) if extra.checked => extra.deal,
            _ => sheet.deal,
        })
    }

    // ---- pressing -----------------------------------------------------------------------------------------------------

    fn press(&mut self, now: f64, key: &str, fonts: &Fonts) {
        let (group, rest) = key.split_once('/').unwrap_or((key, ""));
        match (group, rest) {
            ("sheet", "opt") => {
                if let Some((sheet, _)) = &mut self.sheet
                    && let Some(extra) = &mut sheet.extra
                {
                    extra.checked = !extra.checked;
                    self.stale = true;
                    self.lay_out_sheet(fonts);
                }
            }
            ("sheet", "no") => {
                self.close_sheet(now, fonts);
            }
            ("sheet", "yes") => {
                if let Some(deal) = self.close_sheet(now, fonts) {
                    self.deal(now, deal);
                }
            }
            ("form-llc", _) => self.form_llc(fonts),
            ("home", "offer") => self.register(fonts),
            ("home", "driver") => self.hire_driver(fonts),
            // the row's name is the screen's: "market", "mail", "car/3", "lot/a"
            ("home", to) => self.go(now, to, fonts),
            ("all", to) => match to.strip_prefix("sort/").and_then(Sort::named) {
                Some(sort) => {
                    self.sort = sort;
                    self.refresh(now, fonts);
                }
                None => self.go(now, to, fonts),
            },
            ("move", lot) => {
                let to = self.moves.iter().flatten().find(|m| m.lot == lot);
                match to.map(|m| m.spaces.len()) {
                    // one space it fits: nothing to pick
                    Some(1) => self.move_to(lot, 0, fonts),
                    Some(_) => {
                        let to = format!("move/{}/{lot}", self.here().1);
                        self.go(now, &to, fonts);
                    }
                    None => {}
                }
            }
            ("moveto", space) => {
                let lot = self.place().2.unwrap_or_default().to_owned();
                if let Ok(space) = space.parse() {
                    self.move_to(&lot, space, fonts);
                }
            }
            ("market", lot) => self.go(now, &format!("lot/{lot}"), fonts),
            ("lot", "buy") => self.buy_lot(fonts),
            ("lot", "gps") => self.lot_gps(now),
            ("lot", car) => self.go(now, car, fonts),
            ("car", "deliver") => self.deliver(now, fonts),
            ("car", "gps") => self.car_gps(now),
            ("car", "move") => {
                let to = format!("move/{}", self.here().1);
                self.go(now, &to, fonts);
            }
            ("car", "scuba") => self.add_scuba(fonts),
            ("car", "cancel") => self.unregister(fonts),
            ("settings", choice @ ("all" | "some" | "none")) => {
                self.deal(
                    now,
                    Deal {
                        call: "ssr.set_texts",
                        args: vec![choice.into()],
                        ..Deal::default()
                    },
                );
            }
            ("settings", choice @ ("built" | "left")) => {
                self.deal(
                    now,
                    Deal {
                        call: "ssr.set_platform",
                        args: vec![json!(choice == "built")],
                        ..Deal::default()
                    },
                );
            }
            ("settings", choice) if choice.starts_with("lang-") => {
                self.deal(
                    now,
                    Deal {
                        call: "ssr.set_language",
                        args: vec![choice["lang-".len()..].into()],
                        ..Deal::default()
                    },
                );
            }
            ("mail", id) => {
                let messages = self.status.iter().flat_map(|s| &s.messages);
                match messages
                    .clone()
                    .find(|m| m.id == id)
                    .and_then(|m| m.link.clone())
                    .as_deref()
                {
                    Some("driver") => self.hire_driver(fonts),
                    Some(to) => self.go(now, to, fonts),
                    None => {}
                }
            }
            _ => {}
        }
    }

    fn form_llc(&mut self, fonts: &Fonts) {
        let Some(s) = &self.status else { return };
        let sheet = Sheet {
            kicker: "Tolliver & Associates".to_owned(),
            title: tr("Form Sunshine Storage & Registry LLC?"),
            detail: tr("A one-time fee for the paperwork."),
            amount: Some(s.llc_fee),
            yes: tr("Pay Marv"),
            danger: false,
            extra: None,
            deal: Deal {
                call: "ssr.form_llc",
                done: Some(tr(
                    "Paperwork's filed. Sunshine Storage & Registry is in business.",
                )),
                note: Some(tr("Sunshine is in business.")),
                ..Deal::default()
            },
        };
        self.ask(sheet, fonts);
    }

    fn register(&mut self, fonts: &Fonts) {
        let Some(o) = self
            .status
            .as_ref()
            .and_then(|s| s.current.as_ref())
            .filter(|o| o.ok)
        else {
            return;
        };
        let done = if o.boat.is_some() {
            "Registered. Tie it up in a free slip to keep it there."
        } else if o.air.is_some() {
            "Registered. Set it down on a free spot there to keep it there."
        } else {
            "Registered. Leave it on a free space at the lot to park it."
        };
        let extra = o.scuba.as_ref().map(|scuba| SheetExtra {
            title: t("Add scuba gear, {price}", &[("price", &price(scuba.price))]),
            detail: sentences(&[
                tr("On deck, ready to dive."),
                if scuba.swaps {
                    tr("Replaces the cargo on board now.")
                } else {
                    String::new()
                },
            ]),
            amount: scuba.price,
            checked: false,
            deal: Deal {
                call: "ssr.register",
                args: vec!["scuba".into()],
                done: Some(tr(
                    "Registered, with scuba gear on deck. Tie it up in a free slip to keep it there.",
                )),
                note: Some(tr("Registered.")),
            },
        });
        let sheet = Sheet {
            kicker: tr("Sunshine Registry"),
            title: t("Register the {car}?", &[("car", &o.title)]),
            detail: sentences(&[t("It's kept at {lot}.", &[("lot", &o.lot)]), fee_reason(o)]),
            amount: Some(o.fee.unwrap_or(0.0)),
            yes: tr("Pay & Register"),
            danger: false,
            extra,
            deal: Deal {
                call: "ssr.register",
                done: Some(tr(done)),
                note: Some(tr("Registered.")),
                ..Deal::default()
            },
        };
        self.ask(sheet, fonts);
    }

    fn buy_lot(&mut self, fonts: &Fonts) {
        let Some(l) = self
            .status
            .as_ref()
            .and_then(|s| s.lot(self.here().1))
            .filter(|l| !l.owned)
        else {
            return;
        };
        let bring = match l.air.as_deref() {
            _ if l.water => "You own {lot}. Bring a boat there to register it.",
            Some("hangar") => "You own {lot}. Bring a plane or helicopter there to register it.",
            Some("helipad") => "You own {lot}. Land a helicopter there to register it.",
            _ if l.pad => {
                "You own {lot}. Drive a vehicle or fly a helicopter there to register it."
            }
            _ => "You own {lot}. Drive a vehicle there to register it.",
        };
        let sheet = Sheet {
            kicker: tr("Buy property"),
            title: l.name.clone(),
            detail: t(
                "{spaces}, owned by Sunshine Storage & Registry LLC.",
                &[("spaces", &spaces_line(l))],
            ),
            amount: Some(l.price),
            yes: tr("Buy"),
            danger: false,
            extra: None,
            deal: Deal {
                call: "ssr.buy_lot",
                args: vec![l.id.clone().into()],
                done: Some(t(bring, &[("lot", &l.name)])),
                note: Some(tr("Property bought.")),
            },
        };
        self.ask(sheet, fonts);
    }

    fn lot_gps(&mut self, now: f64) {
        let Some(l) = self.status.as_ref().and_then(|s| s.lot(self.here().1)) else {
            return;
        };
        let deal = Deal {
            call: "ssr.gps_lot",
            args: vec![l.id.clone().into()],
            done: Some(t("{lot} is set as your destination.", &[("lot", &l.name)])),
            note: Some(tr("Destination set.")),
        };
        self.deal(now, deal);
    }

    fn car_gps(&mut self, now: f64) {
        let Some(c) = self.status.as_ref().and_then(|s| s.car(self.here().1)) else {
            return;
        };
        let deal = Deal {
            call: "ssr.gps",
            args: vec![c.id.clone()],
            done: Some(t(
                "Your {car} is set as your destination.",
                &[("car", &c.title)],
            )),
            note: Some(tr("Destination set.")),
        };
        self.deal(now, deal);
    }

    fn deliver(&mut self, now: f64, fonts: &Fonts) {
        let Some(s) = &self.status else { return };
        let Some(c) = s.car(self.here().1) else {
            return;
        };
        let q = &c.quote;
        let deal = Deal {
            call: "ssr.deliver",
            args: vec![c.id.clone()],
            ..Deal::default()
        };
        let car = |english: &str| t(english, &[("car", &c.title)]);
        let (kicker, title, detail, yes, deal) = match q.action.as_deref() {
            Some(action @ ("repair" | "replace")) => {
                let (what, how, yes) = if action == "repair" {
                    (
                        "Repair the {car}?",
                        "Fixed right where it stands.",
                        "Pay & Repair",
                    )
                } else {
                    let how =
                        "The wreck goes, and yours is back in its place with its paint and parts.";
                    ("Replace the {car}?", how, "Pay & Replace")
                };
                ("Sunshine Repairs", car(what), tr(how), yes, deal)
            }
            Some("rebuild") => {
                let how = t(
                    "Back on its space at {lot}, with its paint and parts.",
                    &[("lot", &c.lot_name)],
                );
                let deal = Deal {
                    done: Some(car("Your {car} is back on its space.")),
                    note: Some(tr("Rebuilt.")),
                    ..deal
                };
                (
                    "Sunshine Repairs",
                    car("Rebuild the {car}?"),
                    how,
                    "Pay & Rebuild",
                    deal,
                )
            }
            _ => {
                let bill = if q.repair > 0.0 {
                    "Delivery {price} ({n} mi) + repairs {repairs}."
                } else {
                    "Delivery {price} ({n} mi)."
                };
                let bill = t(
                    bill,
                    &[
                        ("price", &price(q.delivery)),
                        ("n", &number(q.miles)),
                        ("repairs", &dollars(q.repair)),
                    ],
                );
                let back = c.sends.as_deref().map_or_else(String::new, |other| {
                    t("Your {car} goes back to its space.", &[("car", other)])
                });
                let (done, note) = match s.driver.as_ref().filter(|_| q.free) {
                    Some(d) => (
                        t(
                            "{name} is bringing your {car}.",
                            &[("name", &d.name), ("car", &c.title)],
                        ),
                        t("{name} is on the way.", &[("name", &d.name)]),
                    ),
                    None => (car("Your {car} is on its way."), tr("Delivery on its way.")),
                };
                let done = sentences(&[done, back.clone()]);
                let how = sentences(&[
                    bill,
                    tr("Brought to a road near you and marked on your map."),
                    back,
                ]);
                let deal = Deal {
                    done: Some(done),
                    note: Some(note),
                    ..deal
                };
                (
                    "Sunshine Delivery",
                    car("Deliver the {car}?"),
                    how,
                    "Pay & Deliver",
                    deal,
                )
            }
        };
        if q.free || q.total <= 0.0 {
            self.deal(now, deal);
            return;
        }
        let sheet = Sheet {
            kicker: tr(kicker),
            title,
            detail,
            amount: Some(q.total),
            yes: tr(yes),
            danger: false,
            extra: None,
            deal,
        };
        self.ask(sheet, fonts);
    }

    /// Asks before a vehicle goes to space number `space` of those `lot` has for it.
    fn move_to(&mut self, lot: &str, space: usize, fonts: &Fonts) {
        let moving = |c: &Call| matches!(&c.what, Waiting::Deal(d) if d.call == MOVE);
        if self.calls.values().any(moving) {
            return;
        }
        let Some(s) = &self.status else { return };
        let (Some(c), Some(l)) = (s.car(self.here().1), s.lot(lot)) else {
            return;
        };
        let Some(m) = self.moves.iter().flatten().find(|m| m.lot == lot) else {
            return;
        };
        let Some(to) = m.spaces.get(space) else {
            return;
        };
        let mut detail = t(
            "From {lot}, {space}, to {to}, {place}. That's where it's kept from now on.",
            &[
                ("lot", &c.lot_name),
                ("space", &c.space_name()),
                ("to", &l.name),
                ("place", &to.name),
            ],
        );
        if let Some(d) = s.driver.as_ref().filter(|_| m.free) {
            detail.push(' ');
            detail += &t("It's one of {name}'s free runs.", &[("name", &d.name)]);
        }
        let sheet = Sheet {
            kicker: tr("Move vehicle"),
            title: t("Move the {car}?", &[("car", &c.title)]),
            detail,
            amount: Some(m.cost()),
            yes: tr("Move it"),
            danger: false,
            extra: None,
            deal: Deal {
                call: MOVE,
                args: vec![
                    c.id.clone(),
                    m.lot.clone().into(),
                    to.number.clone(),
                    m.total.clone(),
                    m.free.into(),
                ],
                done: Some(t(
                    "{car} is now kept at {lot}.",
                    &[("car", &c.title), ("lot", &l.name)],
                )),
                note: Some(tr("Vehicle moved.")),
            },
        };
        self.ask(sheet, fonts);
    }

    fn add_scuba(&mut self, fonts: &Fonts) {
        let Some(s) = &self.status else { return };
        let Some(c) = s.car(self.here().1) else {
            return;
        };
        let swap = match c.scuba.as_deref() {
            Some("add") => false,
            Some("swap") => true,
            _ => return,
        };
        let sheet = Sheet {
            kicker: tr("Sunshine Marine"),
            title: t("Scuba gear for the {car}?", &[("car", &c.title)]),
            detail: sentences(&[
                tr("On deck, ready to dive."),
                tr("You have to be at the boat."),
                if swap {
                    tr("Replaces the cargo on board now.")
                } else {
                    String::new()
                },
            ]),
            amount: Some(s.scuba_price),
            yes: tr("Pay & Add"),
            danger: false,
            extra: None,
            deal: Deal {
                call: "ssr.add_scuba",
                args: vec![c.id.clone()],
                done: Some(tr("Scuba gear is going on deck.")),
                note: None,
            },
        };
        self.ask(sheet, fonts);
    }

    fn unregister(&mut self, fonts: &Fonts) {
        let Some(c) = self.status.as_ref().and_then(|s| s.car(self.here().1)) else {
            return;
        };
        let sheet = Sheet {
            kicker: tr("Cancel registration"),
            title: t("Take the {car} off the books?", &[("car", &c.title)]),
            detail: tr("There's no refund. The vehicle stays where it is as an ordinary car."),
            amount: None,
            yes: tr("Cancel it"),
            danger: true,
            extra: None,
            deal: Deal {
                call: "ssr.unregister",
                args: vec![c.id.clone()],
                done: Some(t("{car} is off the books.", &[("car", &c.title)])),
                note: Some(tr("Registration cancelled.")),
            },
        };
        self.ask(sheet, fonts);
    }

    fn hire_driver(&mut self, fonts: &Fonts) {
        let Some(d) = self
            .status
            .as_ref()
            .and_then(|s| s.driver.as_ref())
            .filter(|d| !d.hired)
        else {
            return;
        };
        let done = t("{name} is on the payroll.", &[("name", &d.name)]);
        let sheet = Sheet {
            kicker: "Tolliver & Associates".to_owned(),
            title: t("Put {name} on retainer?", &[("name", &d.name)]),
            detail: t(
                "Driver & mechanic: {n} free deliveries a day, repaired on the way. Cars from crime scenes cleaned up \
                 before the tow truck.",
                &[("n", &number(d.per_day))],
            ),
            amount: Some(d.price),
            yes: tr("Pay Marv"),
            danger: false,
            extra: None,
            deal: Deal {
                call: "ssr.hire_driver",
                note: Some(done.chars().take(NOTICE_MAX).collect()),
                done: Some(done),
                ..Deal::default()
            },
        };
        self.ask(sheet, fonts);
    }

    // ---- drawing ------------------------------------------------------------------------------------------------------

    /// Draws the page when anything on it changed since the last time. Returns whether it did.
    pub fn draw(&mut self, canvas: &mut Canvas) -> bool {
        // both are asked: the pictures are taken in either way
        if !(canvas.arrived() | std::mem::take(&mut self.stale)) {
            return false;
        }
        canvas.background(self.scroll);
        canvas.paint(&self.page.ops, -self.scroll);
        canvas.paint(&self.header(&canvas.fonts), 0.0);
        if let Some((said, bad, _)) = &self.toast {
            canvas.paint(&view::toast(&canvas.fonts, said, *bad), 0.0);
        }
        if let Some((_, page)) = &self.sheet {
            canvas.paint(&page.ops, PAGE_H - page.height);
        }
        true
    }

    fn header(&self, fonts: &Fonts) -> Vec<Op> {
        let s = self.status.as_ref();
        let title = match self.screen {
            None | Some(Screen::Closed | Screen::Home) => None,
            Some(Screen::Letter) => Some("Tolliver & Associates".to_owned()),
            Some(Screen::Market) => {
                let sale = s.map_or(0, |s| s.lots.iter().filter(|l| !l.owned).count());
                Some(if sale == 1 {
                    tr("1 Lot for Sale")
                } else {
                    t("{n} Lots for Sale", &[("n", &sale.to_string())])
                })
            }
            Some(Screen::Lot) => {
                let sale = s
                    .and_then(|s| s.lot(self.here().1))
                    .is_some_and(|l| !l.owned);
                Some(tr(if sale { "For Sale" } else { "My Lot" }))
            }
            Some(Screen::All) => Some(match s.map_or(0, |s| s.cars.len()) {
                1 => tr("1 Vehicle"),
                n => t("{n} Vehicles", &[("n", &n.to_string())]),
            }),
            Some(Screen::Move) => Some(tr("Move To")),
            Some(Screen::MoveTo) => Some(tr("Pick a Space")),
            Some(Screen::Car) => Some(tr("My Vehicle")),
            Some(Screen::Spend) => Some(tr("Spending")),
            Some(Screen::Thread) => Some(tr("Messages")),
            Some(Screen::Settings) => Some(tr("Settings")),
            Some(Screen::Tools) => Some(tr("About")),
        };
        view::header(fonts, title.as_deref(), self.bank())
    }
}

/// Whole sentences after each other; empty ones leave no gap.
fn sentences(parts: &[String]) -> String {
    let said: Vec<&str> = parts
        .iter()
        .map(String::as_str)
        .filter(|p| !p.is_empty())
        .collect();
    said.join(" ")
}

/// Why a registration costs what it does, for the vehicles where that isn't plain.
fn fee_reason(o: &Offer) -> String {
    let by_foot = |english: &str, feet: f64, per_foot: f64| {
        let (price, n) = (dollars(per_foot), number(feet));
        t(english, &[("price", &price), ("n", &n)])
    };
    if let Some((feet, per_foot)) = o.boat {
        return by_foot(
            "The state doesn't register boats, so Marv documents it his way: {price} a foot, {n} ft.",
            feet,
            per_foot,
        );
    }
    let grounded = tr("Sunshine doesn't deliver aircraft.");
    if let Some(label) = &o.armed {
        let why = t(
            "That's a {what}. Marv doesn't charge by the foot for something that shoots back: this is what it costs to \
             keep it off every list in the country.",
            &[("what", &label.to_lowercase())],
        );
        return sentences(&[why, grounded]);
    }
    if let Some((_, feet, per_foot)) = &o.air {
        let why = by_foot(
            "Marv files aircraft his way, by size: {price} a foot, {n} ft.",
            *feet,
            *per_foot,
        );
        let triple = if o.off_books {
            tr("Military hardware goes on the books at triple.")
        } else {
            String::new()
        };
        return sentences(&[why, triple, grounded]);
    }
    if o.off_books {
        tr("The state won't register this one, so Marv files it his way. That costs extra.")
    } else if o.estimate {
        tr("The fee is an estimate for this model.")
    } else {
        String::new()
    }
}
