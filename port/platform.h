// What the port puts in place of the Windows parts of upstream's plugins, and their shared entry.
//
// VISE_CALL is the plain Linux convention, but the title's own functions keep theirs: every detour, every original and
// every title function called directly is RG_MSABI. No thread_local in those: GCC does not count all the registers an
// ms_abi function must keep as lost over __tls_get_addr.
#pragma once

#include <pengvin_mod.h>
#include <vise.hpp>

#include <cstddef>
#include <cstdint>

#define RG_MSABI __attribute__((ms_abi))

// Set by src/lib.rs before the plugin is registered with VISE.
struct RgHost {
    uint32_t size;
    const pengvin_host_api_t* pengvin;
    bool (*armored_vehicles)();
    bool (*everything_free)();
    double (*price_multiplier)();
    // An event of the phone script for the app (JSON). Called on the script thread.
    void (*phone_message)(const char* json, size_t len);
    // The newest picture of the app not taken yet (RGBA, wide x high, the page in its first 690 x 1206), good until the next
    // call; null when there's none. No two pictures near each other have one size (src/phone/mod.rs says why).
    const uint8_t* (*phone_frame)(uint64_t* seq, uint32_t* wide, uint32_t* high);
    void (*phone_start)();
    void (*phone_stop)();
    // Reads the files of custom vehicles (src/vehicles.rs) and gives `take` each payload of rgvi.vehicles (JSON), good for that call only.
    void (*custom_vehicles)(void* user, void (*take)(void* user, const char* json, size_t len));
};

extern "C" {
void rg_set_host(const RgHost* host);
void rg_settings_changed();                      // the player changed one: the scripts hear of it on the next tick
bool rg_phone_emit(const char* json, size_t len); // the app's messages for the phone script; any thread
}

namespace rg {

const RgHost& host();
uint64_t now_ms(); // GetTickCount64

// Whether all of [at, at + n) can be read (and written).
bool readable(uintptr_t at, size_t n, bool write = false);
template <typename T>
bool readable(const T* at, size_t n = sizeof(T), bool write = false)
{
    return readable(reinterpret_cast<uintptr_t>(at), n, write);
}
// The title's own bytes at `at` are `bytes`, whatever another mod's hook has written over them.
bool matches(uintptr_t at, const uint8_t* bytes, size_t n);
// Runs `fn(arg)` under PengVIn's fault guard; returns false if a signal was caught.
// Only for title threads (outside VISE ticks/events, which run under VISE's own guard).
bool run_guarded(pengvin_guarded_fn fn, uintptr_t arg);

// There is no __try/__except here. Upstream's plugins use it around what they do in VISE's ticks and events; VISE on Linux
// runs those under a guard of its own, which sees a fault before any other and ends the callback and the plugin. PengVIn's
// run_guarded inside one would catch nothing and be left pointing at a stack frame that's gone. So the title's functions
// are checked by their bytes, and what the plugins read themselves is asked of readable() first.

} // namespace rg

// The four parts, each an upstream plugin of its own. They start with a checked host.
void jammer_start(const vise::Host& api);
void loadout_start(const vise::Host& api);
void perf_start(const vise::Host& api);
void phone_start(const vise::Host& api);
void phone_stop();
// The port's own (vehicle_search.cpp).
void vehicle_search_start(const vise::Host& api);
