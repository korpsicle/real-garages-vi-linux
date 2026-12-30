//! MIT-licensed VISE event-bus registration for PengVIn native mods.
//!
//! Emits `vise:register_plugin` and `vise:register_scripts` on PengVIn's cross-mod event bus and
//! re-emits them whenever `vise:ready` fires, so initialization order between VISE and this mod
//! does not matter.

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use pengvin_mod::events::{EVENT_EXCLUDE_SELF, Events};
use pengvin_mod::{Host, Utf8};

const TOPIC_READY: &str = "vise:ready";
const TOPIC_REGISTER_PLUGIN: &str = "vise:register_plugin";
const TOPIC_REGISTER_SCRIPTS: &str = "vise:register_scripts";

/// Matches `vise_plugin_entry_fn` in `sdk/vise/include/vise.h`.
pub type ViseInitFn = unsafe extern "C" fn(*const c_void, *mut c_void) -> i32;
/// Matches `vise_plugin_shutdown_fn` in `sdk/vise/include/vise.h`.
pub type ViseShutdownFn = unsafe extern "C" fn(*const c_void);

struct RegistrationData {
    events: Events,
    plugin_payload: String,
    scripts_payload: Option<String>,
}

impl RegistrationData {
    fn emit(&self) {
        let _ = self.events.emit(
            TOPIC_REGISTER_PLUGIN,
            &self.plugin_payload,
            EVENT_EXCLUDE_SELF,
        );
        if let Some(payload) = &self.scripts_payload {
            let _ = self
                .events
                .emit(TOPIC_REGISTER_SCRIPTS, payload, EVENT_EXCLUDE_SELF);
        }
    }
}

struct Subscription {
    handle: u64,
    user_ptr: usize,
}

/// Active registration with the VISE host over PengVIn's cross-mod event bus.
pub struct ViseRegistration {
    data: Arc<RegistrationData>,
    sub: Mutex<Option<Subscription>>,
}

impl ViseRegistration {
    pub fn new(
        host: Host,
        name: &str,
        init_fn: ViseInitFn,
        shutdown_fn: ViseShutdownFn,
        scripts_subdir: Option<&str>,
    ) -> Self {
        let mod_dir = host.mod_dir();
        let scripts_dir = scripts_subdir
            .filter(|sub| !sub.is_empty() && !mod_dir.is_empty())
            .map(|sub| Path::new(&mod_dir).join(sub))
            .filter(|path| path.is_dir())
            .and_then(|path| path.to_str().map(str::to_owned));

        Self::from_parts(
            host.events(),
            name,
            mod_dir,
            init_fn as usize,
            shutdown_fn as usize,
            scripts_dir.as_deref(),
        )
    }

    fn from_parts(
        events: Events,
        name: &str,
        mod_dir: &str,
        init_addr: usize,
        shutdown_addr: usize,
        scripts_dir: Option<&str>,
    ) -> Self {
        let plugin_payload = serde_json::json!({
            "name": name,
            "dir": mod_dir,
            "init": format!("{init_addr:#x}"),
            "shutdown": format!("{shutdown_addr:#x}"),
        })
        .to_string();
        let scripts_payload = scripts_dir.map(|dir| {
            serde_json::json!({
                "name": name,
                "dir": dir,
            })
            .to_string()
        });
        Self {
            data: Arc::new(RegistrationData {
                events,
                plugin_payload,
                scripts_payload,
            }),
            sub: Mutex::new(None),
        }
    }

    /// Emits registration events immediately and subscribes to `vise:ready` for late-loading VISE.
    pub fn register(&self) {
        let mut guard = self.sub.lock().unwrap_or_else(PoisonError::into_inner);
        if guard.is_none() {
            let user_ptr = Arc::into_raw(Arc::clone(&self.data)) as usize;
            if let Some(handle) = self
                .data
                .events
                .subscribe(TOPIC_READY, on_vise_ready, user_ptr)
            {
                *guard = Some(Subscription { handle, user_ptr });
            } else {
                // SAFETY: `user_ptr` was just produced by `Arc::into_raw` and never registered.
                unsafe { drop(Arc::from_raw(user_ptr as *const RegistrationData)) };
            }
        }
        drop(guard);
        self.data.emit();
    }

    /// Unsubscribes from `vise:ready` and frees the callback reference.
    pub fn shutdown(&self) {
        let active = self
            .sub
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(sub) = active {
            let _ = self.data.events.unsubscribe(sub.handle);
            // SAFETY: unsubscribed above; this balances `Arc::into_raw` in `register`.
            unsafe { drop(Arc::from_raw(sub.user_ptr as *const RegistrationData)) };
        }
    }
}

impl Drop for ViseRegistration {
    fn drop(&mut self) {
        self.shutdown();
    }
}

unsafe extern "C" fn on_vise_ready(user: usize, _name: Utf8, _payload: Utf8) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if user == 0 {
            return;
        }
        // SAFETY: `user` stays valid until `shutdown()` unsubscribes and reclaims the `Arc`.
        let data = unsafe { &*(user as *const RegistrationData) };
        data.emit();
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use pengvin_mod::events::{EventFn, EventsApi};
    use serde_json::Value;

    struct MockBus {
        emitted: Mutex<Vec<(String, String, u32)>>,
        ready_cb: Mutex<Option<(EventFn, usize)>>,
    }

    impl MockBus {
        fn new() -> Box<Self> {
            Box::new(Self {
                emitted: Mutex::new(Vec::new()),
                ready_cb: Mutex::new(None),
            })
        }

        fn events(&self) -> Events {
            unsafe extern "C" fn subscribe(
                ctx: usize,
                _name: Utf8,
                cb: EventFn,
                user: usize,
            ) -> u64 {
                let bus = unsafe { &*(ctx as *const MockBus) };
                *bus.ready_cb.lock().unwrap() = Some((cb, user));
                1
            }
            unsafe extern "C" fn unsubscribe(ctx: usize, _handle: u64) -> bool {
                let bus = unsafe { &*(ctx as *const MockBus) };
                bus.ready_cb.lock().unwrap().take().is_some()
            }
            unsafe extern "C" fn emit(ctx: usize, name: Utf8, payload: Utf8, flags: u32) -> bool {
                let bus = unsafe { &*(ctx as *const MockBus) };
                let read = |u: Utf8| {
                    if u.data.is_null() || u.len == 0 {
                        String::new()
                    } else {
                        let bytes = unsafe { std::slice::from_raw_parts(u.data, u.len) };
                        std::str::from_utf8(bytes).unwrap_or("").to_owned()
                    }
                };
                bus.emitted
                    .lock()
                    .unwrap()
                    .push((read(name), read(payload), flags));
                true
            }
            Events::new(EventsApi {
                ctx: std::ptr::from_ref(self) as usize,
                subscribe,
                unsubscribe,
                emit,
            })
        }

        fn trigger_ready(&self) {
            if let Some((cb, user)) = *self.ready_cb.lock().unwrap() {
                unsafe { cb(user, Utf8::new(TOPIC_READY), Utf8::new("")) };
            }
        }
    }

    #[test]
    fn emits_plugin_and_scripts_now_and_on_vise_ready() {
        let bus = MockBus::new();
        let reg = ViseRegistration::from_parts(
            bus.events(),
            "real-garages-vi",
            "/mods/real-garages-vi",
            0x1234,
            0x5678,
            Some("/mods/real-garages-vi/scripts"),
        );

        reg.register();
        assert_eq!(bus.emitted.lock().unwrap().len(), 2);

        bus.trigger_ready();
        let events = bus.emitted.lock().unwrap().clone();
        assert_eq!(events.len(), 4);

        assert_eq!(events[0].0, TOPIC_REGISTER_PLUGIN);
        assert_eq!(events[0].2, EVENT_EXCLUDE_SELF);
        let plugin: Value = serde_json::from_str(&events[0].1).unwrap();
        assert_eq!(plugin["name"], "real-garages-vi");
        assert_eq!(plugin["dir"], "/mods/real-garages-vi");
        assert_eq!(plugin["init"], "0x1234");
        assert_eq!(plugin["shutdown"], "0x5678");

        assert_eq!(events[1].0, TOPIC_REGISTER_SCRIPTS);
        assert_eq!(events[1].2, EVENT_EXCLUDE_SELF);
        let scripts: Value = serde_json::from_str(&events[1].1).unwrap();
        assert_eq!(scripts["name"], "real-garages-vi");
        assert_eq!(scripts["dir"], "/mods/real-garages-vi/scripts");

        reg.shutdown();
        assert!(bus.ready_cb.lock().unwrap().is_none());
    }
}
