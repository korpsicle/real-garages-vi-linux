// One VISE plugin for the four upstream ships (rgvi-jammer, rgvi-loadout, rgvi-perf and rgvi-phone).
#include "platform.h"

namespace {
const vise_host_api_v1* g_running = nullptr;
}

extern "C" vise_status_t VISE_CALL rg_vise_plugin_init(const vise_host_api_v1* host, vise_plugin_info_v1* info)
{
    const vise::Host api(host);
    if (const auto st = api.check(); st != VISE_OK) return st;
    if (g_running) return VISE_ERR_ALREADY_REGISTERED;
    if (const auto st = vise::fill_info(info, "real-garages-vi", "0.23.1", "korpsicle"); st != VISE_OK) return st;
    if (!rg::host().pengvin) return VISE_ERR_UNAVAILABLE;
    g_running = host;
    vehicle_search_start(api);
    jammer_start(api);
    loadout_start(api);
    perf_start(api);
    phone_start(api);
    return VISE_OK;
}

// VISE has taken the hooks, ticks and events back already; the detours only touch static state, which stays.
extern "C" void VISE_CALL rg_vise_plugin_shutdown(const vise_host_api_v1* host)
{
    if (g_running != host) return;
    phone_stop();
    g_running = nullptr;
}
