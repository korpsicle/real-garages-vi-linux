//! The mod's settings: upstream's three of `real-garages-vi.ini`, all normal by default.

pub struct Switch {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
}

pub struct Number {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

pub const ARMORED_VEHICLES: Switch = Switch {
    key: "armored_vehicles",
    label: "Rafi sells armor",
    description: "Rafi also sells body armor (levels 1 to 4) and bulletproof tires and glass, for $110,000 to $150,000 each. No shop in the title sells these, and they're strong.",
};

pub const EVERYTHING_FREE: Switch = Switch {
    key: "everything_free",
    label: "Everything is free",
    description: "Lots, registration, deliveries, repairs and everything at Rafi's cost nothing.",
};

pub const PRICE_MULTIPLIER: Number = Number {
    key: "price_multiplier",
    label: "Price multiplier",
    description: "Every price times this number, 0 to 10: 0.5 is half price, 2 is double, 1 is normal.",
    default: 1.0,
    min: 0.0,
    max: 10.0,
    step: 0.1,
};
