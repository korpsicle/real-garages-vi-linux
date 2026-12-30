//! The page's wording: amounts, distances, and what a vehicle or a lot is doing.

use super::status::{Car, Lot, Offer};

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

/// A lot's spaces, a marina's slips, a hangar's stands or a helipad's pads: the word, and one space's own name.
fn unit(lot: Option<&Lot>) -> [&'static str; 4] {
    match lot {
        Some(l) if l.water => ["slip", "slips", "Slip ", "Boat Slip"],
        Some(Lot { air: Some(air), .. }) if air == "hangar" => {
            ["stand", "stands", "Stand ", "Aircraft Stand"]
        }
        Some(Lot { air: Some(air), .. }) if air == "helipad" => ["pad", "pads", "Pad ", "Helipad"],
        _ => ["space", "spaces", "Space ", "Parking Space"],
    }
}

/// "2 of 6 spaces used"
pub fn used(l: &Lot) -> String {
    format!(
        "{} of {} {} used",
        l.used,
        l.slots,
        unit(Some(l))[usize::from(l.slots != 1)]
    )
}

pub fn space_name(lot: Option<&Lot>, slot: u32) -> String {
    let own = lot
        .and_then(|l| l.names.get((slot as usize).checked_sub(1)?))
        .filter(|n| !n.is_empty());
    own.cloned()
        .unwrap_or_else(|| format!("{}{slot}", unit(lot)[2]))
}

/// "2 Boat Slips · up to 62 ft", "3 Parking Spaces"
pub fn spaces_line(l: &Lot) -> String {
    if let Some(text) = &l.spaces_text {
        return text.clone();
    }
    let most = l
        .max_ft
        .map_or_else(String::new, |ft| format!(" · up to {} ft", number(ft)));
    format!(
        "{} {}{}{most}",
        l.slots,
        unit(Some(l))[3],
        if l.slots == 1 { "" } else { "s" }
    )
}

/// "Boat, 39 ft", "Helicopter, 44 ft", else the category.
pub fn size_line(o: &Offer) -> String {
    match (&o.armed, &o.boat, &o.air) {
        (Some(label), _, air) => {
            format!("{label}, {} ft", number(air.as_ref().map_or(0.0, |a| a.1)))
        }
        (None, Some(boat), _) => format!("Boat, {} ft", number(boat.0)),
        (None, None, Some(air)) => format!("{}, {} ft", air.0, number(air.1)),
        _ => o.category.clone(),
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
                let space = self
                    .space
                    .clone()
                    .unwrap_or_else(|| format!("Space {}", self.slot));
                format!("{} · {space}", self.lot_name)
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
        assert_eq!(used(&marina), "1 of 2 slips used");
        let one = Lot {
            slots: 1,
            names: vec!["The Shed".to_owned()],
            ..Lot::default()
        };
        assert_eq!(
            (spaces_line(&one), used(&one)),
            ("1 Parking Space".to_owned(), "0 of 1 space used".to_owned())
        );
        assert_eq!(
            (space_name(Some(&one), 1), space_name(Some(&one), 2)),
            ("The Shed".to_owned(), "Space 2".to_owned())
        );
        assert_eq!(space_name(None, 0), "Space 0");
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
