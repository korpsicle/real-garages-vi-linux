# Real Garages VI for Linux (PengVIn)

> **Not ready yet.** This repository is new and has no release to install. We're bringing the port up to date with the Windows
> version first. Until then, install Real Garages VI from PengVIn's community mod catalog, which has the port at 0.23.1.

Expanded garages, run in the title by **Sunshine Storage & Registry**: form a company with a lawyer, buy lots, marinas and an
airfield from an app on the phone, register your cars, boats and aircraft there, and they stay parked for real. Walk up and
drive one away, or have it brought to you, repaired.

This is the Linux / PengVIn port of [Real Garages VI](https://github.com/korpsicle/real-garages-vi) (currently at 0.30.1,
MIT), maintained collaboratively with **korpsicle**, **gw1337**, and **AR.Levis**. Please report Linux and PengVIn issues in
this repository.

## What it does

- **Sunshine**, an app on the phone: your vehicles and where they are, sorted by lot, name, type or newest, lots for sale,
  deliveries, what you've spent, per-save text settings, and messages from Marv Tolliver, attorney at law. Start with a free space in Key Lento and one
  free registration, then form your LLC to expand.
- **In English, French and Spanish**: the app, Marv and Rafi speak the title's language, or the one you pick in the app's
  Settings.
- **Pictures** of the lots and of your vehicles. The vehicles' are the title's own, read from your copy: none are shipped.
- **Lots, marinas and an airfield** to buy, marked on the pause map. A registered vehicle gets a space of its own and stays as
  you left it, with paint, parts, wear and body damage, through saves and reloads. Eligible boats can also carry usable scuba
  gear on deck, added during registration or later from the boat's page.
- **Moving a vehicle** to another space or lot from its page in the app: free on the same lot, else the price of a delivery
  or one of the driver's free runs.
- **Delivery** to a road near you (open water for a boat), or a driver on retainer with five free runs a day.
- **The Loadout** in every registered car's trunk, also in trucks and vans that have none by themselves.
- **Rafi's Dock, Airstrip and Workshop at Wild Hog Point**: boats at the Dock and planes and helicopters at the Airstrip get paint, liveries, interiors, presets and more; cars, bikes, trucks and buses get work done at the Workshop for 20% less than in town. A Sunshine setting can leave the platform and shelter as they were.
- **Rafi's Garage**: parts, readable ride height with air suspension, a full paint shop, wheels and tires with real names,
  factory presets, wear, custom license plates, a live performance chart and repairs, also for vehicles the title's own shops
  turn away. It's marked on the map from the start, and trackers are jammed nearby.

Upstream's [README](https://github.com/korpsicle/real-garages-vi#readme) describes it all, with pictures and known limits.

## Controls

- The phone: **Sunshine** is on its home screen (or on the next page, with other phone apps). Arrows or D-pad, A, B as in the
  phone itself; the right stick scrolls.
- Drive up to Rafi's door, facing it, and the car is taken in. The shop shows its own keys.

## Settings

In **Pause → Settings → PengVIn → Mods → Real Garages VI**. All three are normal by default and apply to new charges at
once (prices quoted inside Marv's already-rendered texts may keep the previous value until a restart):

- **Rafi sells armor**: body armor in four levels and bulletproof tires and glass. No shop in the title sells these, and
  they're strong.
- **Everything is free**: lots, registration, deliveries, repairs and everything at Rafi's cost nothing.
- **Price multiplier**: every price times this number, 0 to 10 (0.5 is half price, 2 is double, 1 is normal).

Marv's text frequency (**All**, **Only What Matters**, or **None**) is set per save in the Sunshine app's **Settings** page.

## No Sunshine app

If a notice says another phone mod may be in the way, a mod that changes the phone before VISE can block Sunshine's home
screen tile. Disable the conflicting phone mod and restart the title. With other compatible phone apps installed, Sunshine
may appear on the second home page.

## Requirements

- **VISE** from the PengVIn community mod catalog.
- Build 1.0.2.1 of the title. The mod stays off on other builds.

## What the port changes

- The four plugins (`rgvi-jammer`, `rgvi-loadout`, `rgvi-perf`, `rgvi-phone`) are one Linux library. Its hooks use PengVIn's
  detour chains, and what it reads in the title is checked first.
- The title's search for the closest vehicle can fault on one that is only half made. The library keeps those out of the
  search.
- Upstream shows its phone app with a hidden web browser. Here the library draws the same app itself, so no browser is needed.
  It reads the title's pictures of vehicles straight from its files; if they can't be read, the app shows icons.
- The settings are PengVIn's instead of a file.
- The scripts in `scripts/lib`, and the app's languages and pictures of the lots, are upstream's own, fetched unchanged from
  its 0.30.1 release when the mod is installed.
  `real_garages_garage.luau` and `real_garages_phone.luau` have small changes for the above. (If the native library ever
  fails to load, upstream error notices from `scripts/lib` may mention upstream's `.asi` plugin names.)

**Back up your saves before updating from versions before 0.30.0.** Once you save with 0.30.0 or newer, autosaves included,
older versions can't open Sunshine in that save. You can go back to any version from 0.30.0 on at any time. Your story
saves keep a small record of your company, lots and vehicles that the title ignores. Without the mod the vehicles aren't on
their spaces; install it again and everything is back.

## Building it yourself

The build needs a C++20 compiler and Python 3.11 or newer. GitHub does the same for every pull request
([build.yml](.github/workflows/build.yml)) and keeps the zip with the run for 14 days.

- `python3 tools/release.py lib` first: `scripts/lib` and the app's `lang` and `lots` aren't in this repository. They come from the Real Garages VI release named in
  [tools/upstream.toml](tools/upstream.toml); without it the mod stays off and says so in the log.
- `cargo build --release --locked`, then `python3 tools/release.py zip`, makes the zip in `dist`.
- `cargo test --release --locked` runs the library's tests: the plugins against a stand-in for VISE and the title, and the app.
  `RGVI_PREVIEW=<folder>` with it saves pictures of the app's screens there.
- `python3 tests/luau/run.py <folder>` compiles the scripts and tests the phone script. The folder has `luau` and `luau-compile`,
  from [Luau's releases](https://github.com/luau-lang/luau/releases) (0.748, as VISE uses).

## Credits and licences

- **Real Garages VI** © 2026 korpsicle, MIT ([LICENSE](LICENSE)). The port is under the same licence.
- The phone script is based on [phone-kit](https://github.com/dazacode/phone-kit) by dazacode, MIT OR Apache-2.0, used here under
  MIT ([LICENSE-phone-kit.txt](LICENSE-phone-kit.txt)). Putting a picture on the handset was worked out by vise-trailer
  (bagelshootingvertigo) and [Palmshift](https://github.com/Piixell/Palmshift) (Piixell). Reading buttons through the title's
  menu actions follows Swoy's [pull request](https://github.com/dazacode/phone-kit/pull/7) to phone-kit.
- Vehicle models, mod slots, part names and presets, and the reader of a car's parts:
  [Kerosene](https://github.com/ACDevkit/Kerosene), MIT ([LICENSE-Kerosene.txt](LICENSE-Kerosene.txt)).
- The reader of the title's pictures of vehicles: Kerosene's too, a port of [bcpack-rs](https://github.com/Ahmet-Dedeler/bcpack-rs)
  by Ahmet Dedeler, with tables from Microsoft's silicon-rans, MIT ([LICENSE-picture-reader.txt](LICENSE-picture-reader.txt)).
- [VISE](https://github.com/letilav0/VISE) by letilav0, MIT ([LICENSE-VISE.txt](LICENSE-VISE.txt)).
- **pengvin-mod** native mod ABI SDK, MIT ([sdk/pengvin-mod/LICENSE](sdk/pengvin-mod/LICENSE)).
- Registration fees: [the vehicle list](https://github.com/korpsicle/real-garages-vi#credits) upstream names.
- The app's fonts, in the library: Selawik, OFL 1.1 ([LICENSE-Selawik-OFL.txt](LICENSE-Selawik-OFL.txt)), and a subset of Gelasio,
  OFL 1.1 ([LICENSE-Gelasio-OFL.txt](LICENSE-Gelasio-OFL.txt)). It's drawn with tiny-skia and ab_glyph;
  they and the library's other Rust crates are in [LICENSE-rust-libraries.txt](LICENSE-rust-libraries.txt).
