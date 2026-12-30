#include "platform.h"

#include <atomic>
#include <cstring>
#include <ctime>

namespace {

RgHost g_host{};

bool has(size_t offset, size_t size)
{
    return g_host.pengvin && g_host.pengvin->size >= offset + size;
}
#define RG_HAS(field) has(offsetof(pengvin_host_api_t, field), sizeof(pengvin_host_api_t::field))

} // namespace

extern "C" void rg_set_host(const RgHost* host)
{
    if (host && host->size == sizeof(RgHost)) g_host = *host;
}

namespace rg {

const RgHost& host() { return g_host; }

uint64_t now_ms()
{
    timespec t{};
    clock_gettime(CLOCK_MONOTONIC, &t);
    return static_cast<uint64_t>(t.tv_sec) * 1000u + static_cast<uint64_t>(t.tv_nsec) / 1000000u;
}

bool readable(uintptr_t at, size_t n, bool write)
{
    constexpr uintptr_t kUserEnd = 0x0000800000000000ull;
    constexpr uint32_t kNoAccess = 0x01, kGuard = 0x100, kWritable = 0x04 | 0x08 | 0x40 | 0x80;
    if (at < 0x10000 || at >= kUserEnd || n > kUserEnd - at || !RG_HAS(regions) || !g_host.pengvin->regions.query)
        return false;
    const auto& regions = g_host.pengvin->regions;
    for (const uintptr_t end = at + n; at < end;) {
        pengvin_memory_region_t m{};
        m.size = sizeof m;
        if (!regions.query(regions.ctx, at, &m) || m.region_size == 0 || m.state != PENGVIN_MEM_COMMIT ||
            (m.protect & (kNoAccess | kGuard)) || (write && !(m.protect & kWritable)))
            return false;
        const uintptr_t next = m.base + static_cast<uintptr_t>(m.region_size);
        if (next <= at) return false;
        at = next;
    }
    return true;
}

bool matches(uintptr_t at, const uint8_t* bytes, size_t n)
{
    uint8_t own[64];
    if (!at || n > sizeof own) return false;
    if (RG_HAS(detours_more) && g_host.pengvin->detours_more.original_bytes &&
        g_host.pengvin->detours_more.original_bytes(g_host.pengvin->detours_more.ctx, at, own, n))
        return std::memcmp(own, bytes, n) == 0;
    return readable(at, n) && std::memcmp(reinterpret_cast<const void*>(at), bytes, n) == 0;
}

bool run_guarded(pengvin_guarded_fn fn, uintptr_t arg)
{
    if (RG_HAS(memory_ext) && g_host.pengvin->memory_ext.run_guarded) {
        uint32_t sig = 0;
        uintptr_t addr = 0;
        return g_host.pengvin->memory_ext.run_guarded(g_host.pengvin->memory_ext.ctx, fn, arg, &sig, &addr);
    }
    fn(arg);
    return true;
}

} // namespace rg
