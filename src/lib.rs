//! Real Garages VI on PengVIn. The game side is upstream's Luau (`scripts/`), run by VISE; its plugins are upstream's
//! C++ (`port/`), and Sunshine's screen on the phone is drawn here (`phone`).

pub mod phone;
pub mod settings;
pub mod vehicles;
mod vise;

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use pengvin_mod::config::ConfigId;
use pengvin_mod::{Host, LogLevel, NativeMod};
use phone::pictures::{self, Pixels};
use phone::{Outside, Phone};
use serde_json::Value;
use settings::{ARMORED_VEHICLES, EVERYTHING_FREE, PRICE_MULTIPLIER, Switch};
use vise::ViseRegistration;

/// The PE timestamp of the title's build 1.0.2.1, the only one the plugins' offsets are for.
const TITLE_1_0_2_1: u32 = 1_794_606_036;

/// `RgHost` of port/platform.h.
#[repr(C)]
struct RgHost {
    size: u32,
    pengvin: *const c_void,
    armored_vehicles: extern "C" fn() -> bool,
    everything_free: extern "C" fn() -> bool,
    price_multiplier: extern "C" fn() -> f64,
    phone_message: unsafe extern "C" fn(*const c_char, usize),
    phone_frame: unsafe extern "C" fn(*mut u64, *mut u32, *mut u32) -> *const u8,
    phone_start: extern "C" fn(),
    phone_stop: extern "C" fn(),
    custom_vehicles: unsafe extern "C" fn(*mut c_void, TakeText),
}

/// Given a text and its length, good for that call only.
type TakeText = unsafe extern "C" fn(*mut c_void, *const c_char, usize);

unsafe extern "C" {
    fn rg_set_host(host: *const RgHost);
    fn rg_settings_changed();
    fn rg_phone_emit(json: *const c_char, len: usize) -> bool;
    fn rg_vehicle_picture(
        store: *const u32,
        store_len: usize,
        model: *const c_char,
        model_len: usize,
        user: *mut c_void,
        take: unsafe extern "C" fn(*mut c_void, *const u32, u32, u32),
        why: *mut c_char,
        why_size: usize,
    ) -> i32;
    fn rg_vise_plugin_init(host: *const c_void, info: *mut c_void) -> i32;
    fn rg_vise_plugin_shutdown(host: *const c_void);
}

static HOST: OnceLock<Host> = OnceLock::new();
static ARMORED: AtomicBool = AtomicBool::new(false);
static FREE: AtomicBool = AtomicBool::new(false);
static MULTIPLIER: AtomicU64 = AtomicU64::new(PRICE_MULTIPLIER.default.to_bits());
static PHONE: Mutex<Option<Phone>> = Mutex::new(None);
/// The pictures of custom vehicles, by the name the scripts give them. None before their files are read.
static CUSTOM: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);

/// Runs a callback's body; a panic must not cross into C.
fn guarded<T>(otherwise: T, body: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(otherwise)
}

fn log(level: LogLevel, text: &str) {
    if let Some(host) = HOST.get() {
        host.log(level, text);
    }
}

fn the_phone() -> MutexGuard<'static, Option<Phone>> {
    PHONE.lock().unwrap_or_else(PoisonError::into_inner)
}

extern "C" fn armored_vehicles() -> bool {
    ARMORED.load(Ordering::Relaxed)
}

extern "C" fn everything_free() -> bool {
    FREE.load(Ordering::Relaxed)
}

fn clean_multiplier(value: f64) -> f64 {
    if value == 0.0 {
        0.0
    } else if value.is_finite() && (PRICE_MULTIPLIER.min..=PRICE_MULTIPLIER.max).contains(&value) {
        value
    } else {
        PRICE_MULTIPLIER.default
    }
}

extern "C" fn price_multiplier() -> f64 {
    f64::from_bits(MULTIPLIER.load(Ordering::Relaxed))
}

unsafe extern "C" fn phone_message(json: *const c_char, len: usize) {
    guarded((), || {
        if json.is_null() {
            return;
        }
        // SAFETY: VISE's event payload: `len` bytes, live for the call.
        let bytes = unsafe { std::slice::from_raw_parts(json.cast::<u8>(), len) };
        if let (Ok(text), Some(phone)) = (std::str::from_utf8(bytes), the_phone().as_mut()) {
            phone.message(text);
        }
    });
}

unsafe extern "C" fn phone_frame(seq: *mut u64, wide: *mut u32, high: *mut u32) -> *const u8 {
    guarded(std::ptr::null(), || {
        let mut phone = the_phone();
        let Some((number, pixels)) = phone.as_mut().and_then(Phone::frame) else {
            return std::ptr::null();
        };
        let (columns, rows) = phone::size(number);
        // SAFETY: the caller's own variables.
        unsafe {
            *seq = number;
            *wide = columns;
            *high = rows;
        }
        // the phone keeps the memory until the next call, which comes from the same thread
        pixels.as_ptr()
    })
}

extern "C" fn phone_start() {
    guarded((), || {
        let Some(host) = HOST.get() else { return };
        let outside = Outside {
            send: send_to_script,
            log: |text| log(LogLevel::Info, &format!("phone: {text}")),
            vehicles: vehicle_picture,
        };
        match Phone::start(PathBuf::from(host.mod_dir()), outside) {
            Ok(phone) => *the_phone() = Some(phone),
            Err(e) => log(
                LogLevel::Warn,
                &format!("phone: no thread for the app ({e}); there's no Sunshine on the phone"),
            ),
        }
    });
}

extern "C" fn phone_stop() {
    guarded((), || {
        // the thread ends outside the lock
        let phone = the_phone().take();
        drop(phone);
    });
}

fn send_to_script(message: &Value) {
    let text = message.to_string();
    // SAFETY: `text` is live for the call, which copies it.
    unsafe { rg_phone_emit(text.as_ptr().cast(), text.len()) };
}

/// A folder PengVIn names, if it does.
fn folder(name: &str) -> Option<&Path> {
    (!name.is_empty()).then(|| Path::new(name))
}

/// The files of custom vehicles, read anew each time the scripts start.
unsafe extern "C" fn custom_vehicles(user: *mut c_void, take: TakeText) {
    guarded((), || {
        let Some(host) = HOST.get() else { return };
        let mods = folder(host.mod_dir()).and_then(Path::parent);
        let found = vehicles::read(folder(host.data_dir()), mods);
        if found.too_many {
            log(
                LogLevel::Warn,
                "over 300 files of custom vehicles; the ones after that aren't read",
            );
        }
        *CUSTOM.lock().unwrap_or_else(PoisonError::into_inner) = Some(found.pictures);
        for event in found.events {
            // SAFETY: the caller's own function and variable; the text is live for the call.
            unsafe { take(user, event.as_ptr().cast(), event.len()) };
        }
    });
}

/// Where the title's store of pictures is, as one number a character, and when it was looked for. Empty when it can't be used:
/// looked for again after a while, as upstream does.
static STORE: Mutex<Option<(Vec<u32>, Instant)>> = Mutex::new(None);
const LOOK_AGAIN: Duration = Duration::from_secs(30);

fn find_store() -> Vec<u32> {
    let folder = HOST.get().map_or("", |host| host.title_dir());
    let names = ["data", "ttdb", "ui", "ttdb_ui.ttpf"];
    let store = (!folder.is_empty())
        .then(|| pictures::find(folder.as_ref(), &names))
        .flatten();
    let store = store.as_ref().and_then(|path| path.to_str());
    if store.is_none() {
        log(
            LogLevel::Warn,
            "phone: the title's pictures of its vehicles weren't found; the app shows icons",
        );
    }
    store.map_or_else(Vec::new, |path| path.chars().map(u32::from).collect())
}

/// The title's picture of a model, or a custom vehicle's. On the pictures' own thread.
fn vehicle_picture(model: &str) -> Option<Pixels> {
    if model.starts_with("custom_") {
        let custom = CUSTOM.lock().unwrap_or_else(PoisonError::into_inner);
        let file = custom.as_ref()?.get(model)?.clone();
        drop(custom);
        return pictures::jpeg(&std::fs::read(file).ok()?);
    }
    let mut store = STORE.lock().unwrap_or_else(PoisonError::into_inner);
    if (store.as_ref()).is_some_and(|(path, at)| path.is_empty() && at.elapsed() >= LOOK_AGAIN) {
        *store = None;
    }
    let (path, looked) = store.get_or_insert_with(|| (find_store(), Instant::now()));
    if path.is_empty() {
        return None;
    }
    let mut pixels: Option<Pixels> = None;
    let mut why = [0u8; 200];
    // SAFETY: the texts and `why` are live for the call with the lengths given; `take_picture` gets `pixels` back.
    let answer = unsafe {
        rg_vehicle_picture(
            path.as_ptr(),
            path.len(),
            model.as_ptr().cast(),
            model.len(),
            (&raw mut pixels).cast(),
            take_picture,
            why.as_mut_ptr().cast(),
            why.len(),
        )
    };
    let why = CStr::from_bytes_until_nul(&why).unwrap_or_default();
    let why = why.to_string_lossy();
    if answer == 2 {
        // said once for now: no other vehicle's would come either
        path.clear();
        *looked = Instant::now();
        log(
            LogLevel::Warn,
            &format!("phone: the title's pictures: {why}; the app shows icons"),
        );
    } else if answer == 3 {
        log(
            LogLevel::Warn,
            &format!("phone: no picture of {model}: {why}"),
        );
    }
    pixels
}

unsafe extern "C" fn take_picture(user: *mut c_void, from: *const u32, wide: u32, high: u32) {
    guarded((), || {
        // SAFETY: rg_vehicle_picture's own pixels, wide x high of them, and the `pixels` it was given.
        let (from, to) = unsafe {
            (
                std::slice::from_raw_parts(from, wide as usize * high as usize),
                &mut *user.cast::<Option<Pixels>>(),
            )
        };
        let rgba = |p: &u32| {
            let [b, g, r, a] = p.to_le_bytes();
            [r, g, b, a]
        };
        *to = Some(Pixels {
            wide,
            high,
            data: from.iter().flat_map(rgba).collect(),
        });
    });
}

unsafe extern "C" fn on_switch(user: usize, _id: ConfigId, on: bool) {
    guarded((), || {
        let which = if user == 0 { &ARMORED } else { &FREE };
        which.store(on, Ordering::Relaxed);
        // SAFETY: only sets an atomic flag.
        unsafe { rg_settings_changed() };
    });
}

unsafe extern "C" fn on_multiplier(_user: usize, _id: ConfigId, value: f64) {
    guarded((), || {
        MULTIPLIER.store(clean_multiplier(value).to_bits(), Ordering::Relaxed);
        // SAFETY: only sets an atomic flag.
        unsafe { rg_settings_changed() };
    });
}

fn setup_settings(host: Host) {
    let config = host.config();
    let register = |sw: &Switch, user: usize, value: &AtomicBool| {
        let id = config.register_bool(
            sw.key,
            sw.label,
            sw.description,
            false,
            Some(on_switch as _),
            user,
        );
        value.store(id.is_some_and(|id| config.get_bool(id)), Ordering::Relaxed);
    };
    register(&ARMORED_VEHICLES, 0, &ARMORED);
    register(&EVERYTHING_FREE, 1, &FREE);
    let mult = config
        .register_float(
            PRICE_MULTIPLIER.key,
            PRICE_MULTIPLIER.label,
            PRICE_MULTIPLIER.description,
            PRICE_MULTIPLIER.default,
            PRICE_MULTIPLIER.min,
            PRICE_MULTIPLIER.max,
            PRICE_MULTIPLIER.step,
            Some(on_multiplier as _),
            0,
        )
        .map_or(PRICE_MULTIPLIER.default, |id| {
            clean_multiplier(config.get_float(id))
        });
    MULTIPLIER.store(mult.to_bits(), Ordering::Relaxed);
}

struct RealGaragesVi {
    /// None on another build of the title.
    vise: Option<ViseRegistration>,
}

impl NativeMod for RealGaragesVi {
    fn init(host: Host) -> Result<Self, String> {
        let _ = HOST.set(host);
        setup_settings(host);
        let timestamp = host.title_timestamp();
        if timestamp != TITLE_1_0_2_1 {
            host.log(
                LogLevel::Warn,
                &format!("only for title build 1.0.2.1 (this one is {timestamp:#010x}); off"),
            );
            return Ok(Self { vise: None });
        }
        if !PathBuf::from(host.mod_dir())
            .join("scripts/lib/real_garages_core.luau")
            .is_file()
        {
            // built by hand, without the files the catalog fetches: the scripts would only fail one after another
            host.log(
                LogLevel::Error,
                "scripts/lib is missing: install the mod from Browse, or see its README; off",
            );
            return Ok(Self { vise: None });
        }
        let table = RgHost {
            size: size_of::<RgHost>() as u32,
            pengvin: std::ptr::from_ref(host.raw()).cast(),
            armored_vehicles,
            everything_free,
            price_multiplier,
            phone_message,
            phone_frame,
            phone_start,
            phone_stop,
            custom_vehicles,
        };
        // there from the start, so a player can find where their own files go
        if let Some(data) = folder(host.data_dir()) {
            let _ = std::fs::create_dir_all(data.join(vehicles::OWN));
        }
        // SAFETY: the plugin copies the table; the host's own lives as long as the process.
        unsafe { rg_set_host(&raw const table) };
        Ok(Self {
            vise: Some(ViseRegistration::new(
                host,
                "real-garages-vi",
                rg_vise_plugin_init,
                rg_vise_plugin_shutdown,
                Some("scripts"),
            )),
        })
    }

    fn register(&self, _host: Host) -> Result<(), String> {
        if let Some(vise) = &self.vise {
            vise.register();
        }
        Ok(())
    }

    fn shutdown(&self) {
        if let Some(vise) = &self.vise {
            vise.shutdown();
        }
        phone_stop();
    }
}

pengvin_mod::declare_mod!(RealGaragesVi);

#[cfg(test)]
mod tests {
    use super::clean_multiplier;

    #[test]
    fn clean_multiplier_validates_and_normalizes() {
        assert_eq!(clean_multiplier(0.0).to_bits(), 0.0_f64.to_bits());
        assert_eq!(clean_multiplier(-0.0).to_bits(), 0.0_f64.to_bits());
        assert_eq!(clean_multiplier(0.5), 0.5);
        assert_eq!(clean_multiplier(10.0), 10.0);
        assert_eq!(clean_multiplier(-1.0), 1.0);
        assert_eq!(clean_multiplier(25.0), 1.0);
        assert_eq!(clean_multiplier(f64::NAN), 1.0);
        assert_eq!(clean_multiplier(f64::INFINITY), 1.0);
        assert_eq!(clean_multiplier(f64::NEG_INFINITY), 1.0);
    }
}
