//! The page's wording: amounts, distances, and what a vehicle or a lot is doing.

use super::status::{Car, Destination, Lot, Offer};

/// `english` with its {names} filled in.
pub fn t(english: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(english.len());
    let mut rest = english;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        rest = &rest[open..];
        let Some(close) = rest.find('}') else { break };
        match args.iter().find(|(name, _)| *name == &rest[1..close]) {
            Some((_, value)) => out.push_str(value),
            None => out.push_str(&rest[..=close]),
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}

/// A number as JavaScript writes it: no point on a whole one.
pub fn number(n: f64) -> String {
    if n == n.trunc() && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

/// "$12,500"; up to three decimals.
pub fn dollars(n: f64) -> String {
    let shown = format!("{:.3}", n.abs());
    let (whole, part) = shown.split_once('.').unwrap_or((&shown, ""));
    let mut out = String::from(if n < 0.0 { "$-" } else { "$" });
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    let part = part.trim_end_matches('0');
    if !part.is_empty() {
        out.push('.');
        out.push_str(part);
    }
    out
}

pub fn price(n: f64) -> String {
    if n == 0.0 {
        "Free".to_owned()
    } else {
        dollars(n)
    }
}

/// Distances as the title's map shows them: feet up close, miles further out.
pub fn imperial(m: f64) -> String {
    let (ft, mi) = (m * 3.28084, m / 1609.344);
    if mi < 0.1 {
        format!("{} ft", number((ft / 10.0).round() * 10.0))
    } else if mi < 10.0 {
        format!("{mi:.1} mi")
    } else {
        format!("{mi:.0} mi")
    }
}

/// The parts that aren't empty, with a dot between.
pub fn dotted(parts: &[String]) -> String {
    parts
        .iter()
        .filter(|p| !p.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// How a lot's spaces, a marina's slips, a hangar's stands or a helipad's pads are spoken of.
struct Unit {
    used: &'static str,
    one: &'static str,
    fits: &'static str,
    name: &'static str,
    single: &'static str,
    many: &'static str,
}

fn unit(lot: Option<&Lot>) -> Unit {
    match lot {
        Some(l) if l.water => Unit {
            used: "{used} of {n} slips",
            one: "1 slip it fits",
            fits: "{n} slips it fits",
            name: "Slip {n}",
            single: "1 Boat Slip",
            many: "{n} Boat Slips",
        },
        Some(Lot { air: Some(air), .. }) if air == "hangar" => Unit {
            used: "{used} of {n} stands",
            one: "1 stand it fits",
            fits: "{n} stands it fits",
            name: "Stand {n}",
            single: "1 Aircraft Stand",
            many: "{n} Aircraft Stands",
        },
        Some(Lot { air: Some(air), .. }) if air == "helipad" => Unit {
            used: "{used} of {n} pads",
            one: "1 pad it fits",
            fits: "{n} pads it fits",
            name: "Pad {n}",
            single: "1 Helipad",
            many: "{n} Helipads",
        },
        _ => Unit {
            used: "{used} of {n} spaces",
            one: "1 space it fits",
            fits: "{n} spaces it fits",
            name: "Space {n}",
            single: "1 Parking Space",
            many: "{n} Parking Spaces",
        },
    }
}

/// "2 of 6 spaces"
pub fn used(l: &Lot) -> String {
    let (used, n) = (l.used.to_string(), l.slots.to_string());
    t(unit(Some(l)).used, &[("used", &used), ("n", &n)])
}

pub fn space_name(lot: Option<&Lot>, slot: u32) -> String {
    let own = lot
        .and_then(|l| l.names.get((slot as usize).checked_sub(1)?))
        .filter(|n| !n.is_empty());
    own.cloned()
        .unwrap_or_else(|| t(unit(lot).name, &[("n", &slot.to_string())]))
}

/// "2 Boat Slips · up to 62 ft", "3 Parking Spaces · up to large"
pub fn spaces_line(l: &Lot) -> String {
    let spaces = l.spaces_text.clone().unwrap_or_else(|| {
        let u = unit(Some(l));
        let n = l.slots.to_string();
        let most = l
            .max_ft
            .map_or_else(String::new, |ft| t("up to {n} ft", &[("n", &number(ft))]));
        dotted(&[
            t(if l.slots == 1 { u.single } else { u.many }, &[("n", &n)]),
            most,
        ])
    });
    dotted(&[spaces, l.sizes.clone().unwrap_or_default()])
}

/// "1.4 mi from there · 2 spaces it fits"
pub fn to_where(to: &Destination, lot: &Lot) -> String {
    let u = unit(Some(lot));
    let way = if to.here {
        t("Its lot now", &[])
    } else {
        t(
            "{away} from there",
            &[("away", &imperial(to.miles * 1609.344))],
        )
    };
    let n = to.spaces.len();
    dotted(&[
        way,
        t(
            if n == 1 { u.one } else { u.fits },
            &[("n", &n.to_string())],
        ),
    ])
}

/// In which order two names go: numbers by their size, letters whatever their case.
pub fn by_name(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    let digits = |from: &mut std::iter::Peekable<std::str::Chars>| {
        let mut n = 0u64;
        while let Some(d) = from.peek().and_then(|c| c.to_digit(10)) {
            n = n.saturating_mul(10).saturating_add(u64::from(d));
            from.next();
        }
        n
    };
    loop {
        let order = match (a.peek().copied(), b.peek().copied()) {
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                digits(&mut a).cmp(&digits(&mut b))
            }
            (Some(x), Some(y)) => {
                a.next();
                b.next();
                x.to_lowercase().cmp(y.to_lowercase())
            }
            (x, y) => return x.is_some().cmp(&y.is_some()),
        };
        if order.is_ne() {
            return order;
        }
    }
}

/// "Boat, 39 ft", "Helicopter, 44 ft", "Commercial, oversize", else the category.
pub fn size_line(o: &Offer) -> String {
    match (&o.armed, &o.boat, &o.air) {
        (Some(label), _, air) => {
            format!("{label}, {} ft", number(air.as_ref().map_or(0.0, |a| a.1)))
        }
        (None, Some(boat), _) => format!("Boat, {} ft", number(boat.0)),
        (None, None, Some(air)) => format!("{}, {} ft", air.0, number(air.1)),
        _ => match &o.size {
            Some(size) => format!("{}, {size}", o.category),
            None => o.category.clone(),
        },
    }
}

impl Car {
    pub fn is_heli(&self) -> bool {
        self.kind
            .as_ref()
            .map_or(self.category == "Helicopters", |k| k == "heli")
    }

    pub fn is_bike(&self) -> bool {
        self.category.contains("Motorcycle")
    }

    pub fn icon(&self) -> &'static str {
        if self.boat {
            "boat"
        } else if self.is_heli() {
            "heli"
        } else if self.air {
            "plane"
        } else if self.is_bike() {
            "bike"
        } else {
            "car"
        }
    }

    /// A vehicle on its way to you shows as that, whatever it was before.
    pub fn shown_state(&self) -> &str {
        if self.coming.is_some() {
            "coming"
        } else {
            &self.state
        }
    }

    pub fn state_name(&self) -> &'static str {
        match self.shown_state() {
            "coming" => "On its way",
            "parked" => "Parked",
            "with_you" => "With you",
            "wrecked" => "Wrecked",
            "home" => "Going home",
            "delivered" => "Delivered",
            _ => "Out",
        }
    }

    pub fn space_name(&self) -> String {
        self.space
            .clone()
            .unwrap_or_else(|| t("Space {n}", &[("n", &self.slot.to_string())]))
    }

    pub fn line(&self) -> String {
        if let Some(s) = self.coming {
            return if s > 0.0 {
                format!("Arriving in {} s", number(s))
            } else {
                "Arriving any moment".to_owned()
            };
        }
        let away = self.away.map(imperial);
        match (self.state.as_str(), away) {
            ("delivered", Some(d)) => format!("Delivered · {d} from you"),
            ("delivered", None) => "Delivered near you".to_owned(),
            ("parked", _) => {
                format!("{} · {}", self.lot_name, self.space_name())
            }
            ("with_you", _) => "Out with you".to_owned(),
            ("wrecked", Some(d)) => format!("Wrecked, {d} from you"),
            ("wrecked", None) => "Wrecked".to_owned(),
            ("home", _) => format!("On its way back to {}", self.lot_name),
            (_, Some(d)) => format!("Left {d} from you"),
            (_, None) => "Out · last seen with you".to_owned(),
        }
    }

    /// Where it goes in the list: with you first, parked last.
    pub fn order(&self) -> u32 {
        match self.shown_state() {
            "with_you" => 0,
            "coming" | "delivered" => 1,
            "wrecked" | "out" => 2,
            "home" => 3,
            "parked" => 4,
            _ => 5,
        }
    }

    /// The line under a vehicle's facts.
    pub fn hint(&self, keep: f64) -> String {
        if self.coming.is_some() {
            return if self.boat {
                "Sunshine is bringing it round by water, as close as it can get to you. It'll be marked on your map."
            } else {
                "Sunshine is bringing it to a road near you. It'll be marked on your map."
            }
            .to_owned();
        }
        match self.state.as_str() {
            "delivered" => "Waiting for you nearby, marked on your map.",
            "parked" if self.air => "Waiting where you left it. Sunshine doesn't deliver aircraft: you fly it out.",
            "parked" => "Waiting on its space. Get in and drive it away whenever you like.",
            "with_you" if self.air => {
                "Set it down on a free spot at its helipad or hangar to put it away, or leave it anywhere: it stays there, marked on your map."
            }
            "with_you" => {
                "Bring it back to a free space at your lot to park it, or leave it anywhere: it stays there, marked on your map."
            }
            "out" if self.boat || self.air || self.is_bike() => {
                let what = match self.icon() {
                    "boat" => "boat",
                    "heli" => "helicopter",
                    "plane" => "plane",
                    _ => "motorcycle",
                };
                let extra = if self.air {
                    " Sunshine doesn't deliver aircraft."
                } else {
                    ""
                };
                return format!("It stays where you left it, marked on your map, until you use another {what} of yours.{extra}");
            }
            "out" => {
                return format!(
                    "It stays where you left it, marked on your map. Sunshine leaves {} cars out: one more, and the one you haven't used the longest goes back to its space.",
                    number(keep)
                );
            }
            "home" => "Sunshine is bringing it back to its space.",
            "wrecked" if self.quote.action.as_deref() == Some("replace") => {
                "Sunshine can replace it right here, with its paint and parts."
            }
            "wrecked" if self.air => "Sunshine can rebuild it, with its paint and parts, and put it back on its space.",
            "wrecked" => "Have it delivered: it comes back rebuilt, with its paint and parts.",
            _ => "",
        }
        .to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts() {
        let cases = [
            (0.0, "$0"),
            (950.0, "$950"),
            (25_000.0, "$25,000"),
            (1_234_567.5, "$1,234,567.5"),
            (-300.0, "$-300"),
        ];
        for (n, want) in cases {
            assert_eq!(dollars(n), want);
        }
        assert_eq!(
            (price(0.0), price(100.0)),
            ("Free".to_owned(), "$100".to_owned())
        );
    }

    #[test]
    fn distances() {
        let cases = [
            (0.0, "0 ft"),
            (30.0, "100 ft"),
            (160.0, "520 ft"),
            (161.0, "0.1 mi"),
            (3000.0, "1.9 mi"),
            (20_000.0, "12 mi"),
        ];
        for (m, want) in cases {
            assert_eq!(imperial(m), want);
        }
    }

    #[test]
    fn spaces() {
        let marina = Lot {
            water: true,
            slots: 2,
            used: 1,
            max_ft: Some(62.0),
            ..Lot::default()
        };
        assert_eq!(spaces_line(&marina), "2 Boat Slips · up to 62 ft");
        assert_eq!(used(&marina), "1 of 2 slips");
        let one = Lot {
            slots: 1,
            names: vec!["The Shed".to_owned()],
            ..Lot::default()
        };
        assert_eq!(
            (spaces_line(&one), used(&one)),
            ("1 Parking Space".to_owned(), "0 of 1 spaces".to_owned())
        );
        assert_eq!(
            (space_name(Some(&one), 1), space_name(Some(&one), 2)),
            ("The Shed".to_owned(), "Space 2".to_owned())
        );
        assert_eq!(space_name(None, 0), "Space 0");
    }

    #[test]
    fn sizes_and_ways() {
        let lot = Lot {
            slots: 3,
            sizes: Some("up to large".to_owned()),
            ..Lot::default()
        };
        assert_eq!(spaces_line(&lot), "3 Parking Spaces · up to large");
        let mut to = Destination {
            miles: 1.4,
            spaces: vec![Default::default(); 2],
            ..Destination::default()
        };
        assert_eq!(to_where(&to, &lot), "1.4 mi from there · 2 spaces it fits");
        to.here = true;
        to.spaces.pop();
        assert_eq!(to_where(&to, &lot), "Its lot now · 1 space it fits");
        let truck = Offer {
            category: "Commercial".to_owned(),
            size: Some("oversize".to_owned()),
            ..Offer::default()
        };
        assert_eq!(size_line(&truck), "Commercial, oversize");
        assert_eq!(t("{n} of {what}", &[("n", "{what}")]), "{what} of {what}");
    }

    #[test]
    fn names_in_order() {
        let mut all = ["vapid 10", "Vapid 9", "Bravado", "9F", "Vapid"];
        all.sort_by(|a, b| by_name(a, b));
        assert_eq!(all, ["9F", "Bravado", "Vapid", "Vapid 9", "vapid 10"]);
    }

    #[test]
    fn aircraft_out_hint() {
        let plane = Car {
            state: "out".to_owned(),
            air: true,
            category: "Planes".to_owned(),
            ..Car::default()
        };
        assert!(
            plane
                .hint(2.0)
                .ends_with("Sunshine doesn't deliver aircraft.")
        );
        let boat = Car {
            state: "out".to_owned(),
            boat: true,
            category: "Boats".to_owned(),
            ..Car::default()
        };
        assert!(!boat.hint(2.0).contains("aircraft"));
    }
}
