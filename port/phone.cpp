// Sunshine's screen: takes the pictures the app draws (src/phone) to the title as textures, and its messages to and from
// real_garages_phone.luau. In place of upstream's rgvi_phone.c, which starts a web page's process and passes files.
//
// Events (VISE event bus, JSON payloads), as upstream's but for the frame:
//   rgvi_phone.to_host  in   for the app; {"t":"free"} is for this file: no picture of ours is on the phone any more
//   rgvi_phone.host     out  from the app; {"t":"frame","key":"0x..","name":"..","w":columns,"h":rows,"seq":n}: draw the
//                            first 690 x 1206 of this picture from now on
#include "platform.h"

#include <vise/game_ui.hpp>

#include <atomic>
#include <cstdio>
#include <cstring>
#include <dlfcn.h>
#include <mutex>
#include <string_view>

namespace {

// The newest picture and the two before it, which the title may still be drawing: it's a frame or two behind scripts.
constexpr int kKept = 3;

vise::Host g_api(nullptr);
std::mutex g_api_lock; // the app sends from its own thread
vise_gameui_api_v1 g_ui{};
struct Kept {
    uint64_t key = 0;
    bool drop = false;
};
Kept g_kept[kKept];
bool g_free = false; // events and ticks both run on the script thread
int g_failed = 0;

using GetUi = int(VISE_CALL*)(void*, uint32_t);

bool screens()
{
    if (g_ui.picture_rgba) return true;
    static const auto get = [] {
        Dl_info info{};
        const auto in_vise = reinterpret_cast<const void*>(g_api.get()->log);
        if (!dladdr(in_vise, &info) || !info.dli_fname) return GetUi(nullptr);
        void* const lib = dlopen(info.dli_fname, RTLD_NOW | RTLD_NOLOAD);
        void* const found = dlsym(lib ? lib : RTLD_DEFAULT, "vise_core_get_gameui_api");
        if (lib) dlclose(lib); // VISE stays loaded: this mod requires it
        return reinterpret_cast<GetUi>(found);
    }();
    vise_gameui_api_v1 now{};
    if (!get || !get(&now, sizeof now) || !now.available || !now.picture_release ||
        now.size < offsetof(vise_gameui_api_v1, picture_rgba) + sizeof now.picture_rgba)
        return false;
    g_ui = now;
    return g_ui.picture_rgba != nullptr;
}

void drop_pictures()
{
    for (auto& k : g_kept) {
        if (!k.drop) continue;
        // in use: again on the next tick
        const auto st = g_ui.picture_release(g_ui.ctx, k.key);
        if (st == VISE_ERR_UNAVAILABLE) continue;
        if (st != VISE_OK && st != VISE_ERR_NOT_FOUND) {
            char line[96];
            std::snprintf(line, sizeof line, "real garages: a picture of Sunshine wasn't released (status %d)", int(st));
            g_api.log(VISE_LOG_WARN, line);
        }
        k = {};
    }
}

void VISE_CALL on_tick(void*, double)
{
    if (g_free) {
        g_free = false;
        for (auto& k : g_kept) k.drop = k.key != 0;
    }
    if (g_ui.picture_release) drop_pictures();
    uint64_t seq = 0;
    uint32_t wide = 0, high = 0;
    const uint8_t* const pixels = rg::host().phone_frame(&seq, &wide, &high);
    if (!pixels) return;
    if (!screens()) {
        if (g_failed++ == 0) g_api.log(VISE_LOG_WARN, "real garages: this VISE can't take pictures; Sunshine stays blank");
        return;
    }
    char name[32];
    const int slot = static_cast<int>(seq % kKept);
    std::snprintf(name, sizeof name, "rgvi_frame_%d", slot);
    uint64_t key = 0;
    const auto st = g_ui.picture_rgba(g_ui.ctx, name, wide, high, pixels, size_t(wide) * high * 4, &key);
    if (st != VISE_OK || !key) {
        char line[96];
        std::snprintf(line, sizeof line, "real garages: the title didn't take a picture of Sunshine (status %d)", int(st));
        if (g_failed++ < 5) g_api.log(VISE_LOG_WARN, line);
        return;
    }
    g_kept[slot] = {key, false};
    char json[128];
    std::snprintf(json, sizeof json, "{\"t\":\"frame\",\"key\":\"0x%016llX\",\"name\":\"%s\",\"w\":%u,\"h\":%u,\"seq\":%llu}",
                  static_cast<unsigned long long>(key), name, wide, high, static_cast<unsigned long long>(seq));
    g_api.emit_event("rgvi_phone.host", json);
}

void VISE_CALL on_to_host(void*, vise_str_view_t, vise_str_view_t payload)
{
    if (!payload.data) return;
    if (vise::view(payload) == "{\"t\":\"free\"}") {
        g_free = true;
        return;
    }
    rg::host().phone_message(payload.data, payload.len);
}

} // namespace

extern "C" bool rg_phone_emit(const char* json, size_t len)
{
    const std::lock_guard lock(g_api_lock);
    return g_api && g_api.emit_event("rgvi_phone.host", {json, len}, VISE_EVENT_EMIT_DEFERRED) == VISE_OK;
}

void phone_start(const vise::Host& api)
{
    if (!api.has_events()) {
        api.log(VISE_LOG_WARN, "real garages: this VISE has no events; there's no Sunshine on the phone");
        return;
    }
    {
        const std::lock_guard lock(g_api_lock);
        g_api = api;
    }
    vise_handle_t h{};
    api.subscribe_event("rgvi_phone.to_host", &on_to_host, nullptr, &h);
    api.register_tick(&on_tick, nullptr, &h);
    rg::host().phone_start();
}

void phone_stop()
{
    rg::host().phone_stop();
    const std::lock_guard lock(g_api_lock);
    g_api = vise::Host(nullptr);
    // the pictures go with VISE
    g_ui = {};
    for (auto& k : g_kept) k = {};
    g_free = false;
}
