// The port's own: keeps the title's search for the closest vehicle from faulting.
//
// The script looks for each car it makes with VEHICLE::GET_CLOSEST_VEHICLE, often while others come and go. The title asks
// a filter (fn 0x144AAD3A0) about every vehicle near. The filter reads the vehicle's lock component and, for each occupant,
// one of the ped's, and takes both for granted; one that is only half made or half gone has none, and the title reads
// address 8 or 0x650. The call is lost then, and with it the delivery. Here the filter is asked only about vehicles that have
// them. It would have faulted on the others or said no: nothing it answers changes.
#include "platform.h"

#include <atomic>
#include <cstdio>
#include <span>

namespace {

// bool (vehicle, int model, uint32_t flags). It starts with eight pushes and sub rsp,78, which PengVIn moves.
constexpr uint64_t kFilterRva = 0x04AAD3A0;
constexpr uint8_t kFilterStart[] = {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83,
                                    0xEC, 0x78, 0x0F, 0xB6, 0x81, 0xFA, 0x00, 0x00, 0x00, 0x44, 0x89, 0xC6, 0x89, 0xD3,
                                    0x48, 0x89, 0xCF, 0x41, 0xF7, 0xC0, 0x00, 0x70, 0x00, 0x00};
constexpr size_t kMoved = 16;
// The lock component of an ECS id, or null (as in rgvi_loadout.cpp).
constexpr uint64_t kLockRva = 0x04EB3780;
constexpr uint8_t kLockStart[] = {0xB8, 0x11, 0x05, 0x00, 0x00, 0x48, 0x8D, 0x15, 0x24, 0xBC, 0xD0, 0x05,
                                  0xC4, 0xE2, 0x78, 0xF7, 0xC1, 0x4C, 0x69, 0xC0, 0x38, 0x02, 0x00, 0x00};
// The ped component of an ECS id, or null.
constexpr uint64_t kPedPartRva = 0x04DA10F0;
constexpr uint8_t kPedPartStart[] = {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00,
                                     0x75, 0x3A, 0x81, 0xE1, 0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D};
// How many seats the vehicle (the lock component's, at +8) has.
constexpr uint64_t kSeatsRva = 0x04DB6280;
constexpr uint8_t kSeatsStart[] = {0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x0C,
                                   0x0F, 0xB6, 0x80, 0x3D, 0x08, 0x00, 0x00, 0x48, 0x83, 0xC4, 0x28, 0xC3};
// Who sits in a seat (of the lock component's list, at +0x40), or null.
constexpr uint64_t kOccupantRva = 0x04DB6390;
constexpr uint8_t kOccupantStart[] = {0x83, 0xFA, 0x0F, 0x77, 0x5F, 0x89, 0xD0, 0x8B, 0x54, 0x81, 0x44, 0x48, 0x81, 0xFA,
                                      0xFF, 0xFF, 0x01, 0x00, 0x75, 0x03, 0x31, 0xC0, 0xC3};

constexpr uint8_t kPedType = 3; // entity +0x30

using FilterFn = bool RG_MSABI(const uint8_t* vehicle, int model, uint32_t flags);
using ComponentFn = uint8_t* RG_MSABI(uint32_t ecs);
using SeatsFn = uint32_t RG_MSABI(const uint8_t* vehicle);
using OccupantFn = const uint8_t* RG_MSABI(const uint8_t* list, uint32_t seat);

vise::Host g_api(nullptr);
FilterFn* g_original = nullptr;
ComponentFn* g_lock = nullptr;
ComponentFn* g_ped_part = nullptr;
SeatsFn* g_seats = nullptr;
OccupantFn* g_occupant = nullptr;
std::atomic<uint32_t> g_passed_over{0};

uint32_t ecs_of(const uint8_t* entity) { return *reinterpret_cast<const uint32_t*>(entity + 0x9C); }

// Whether the filter says no at once, by the vehicle's state, and reads nothing more.
bool passed_by(const uint8_t* vehicle, uint32_t flags)
{
    const uint8_t state = vehicle[0xFA];
    return !(flags & 0x7000) && state != 0 && state != 3 && state != 7;
}

// Whether everything the filter reads without asking is there.
bool whole(const uint8_t* vehicle)
{
    const uint8_t* const lock = g_lock(ecs_of(vehicle));
    const uint8_t* const owner = lock ? *reinterpret_cast<const uint8_t* const*>(lock + 8) : nullptr;
    if (!owner) return false;
    const uint32_t seats = g_seats(owner);
    for (uint32_t i = 0; i < seats; ++i) {
        const uint8_t* const ped = g_occupant(lock + 0x40, i);
        if (!ped || ped[0x30] != kPedType) continue;
        const uint8_t* const part = g_ped_part(ecs_of(ped));
        if (!part || !*reinterpret_cast<const uint8_t* const*>(part + 0x650)) return false;
    }
    return true;
}

RG_MSABI bool on_filter(const uint8_t* vehicle, int model, uint32_t flags)
{
    if (vehicle && !passed_by(vehicle, flags) && !whole(vehicle)) {
        g_passed_over.fetch_add(1, std::memory_order_relaxed);
        return false;
    }
    return g_original(vehicle, model, flags);
}

void VISE_CALL on_tick(void*, double)
{
    static uint32_t told = 0;
    const uint32_t n = g_passed_over.load(std::memory_order_relaxed);
    if (n == told || n < told * 2) return; // the first, then at every doubling
    told = n;
    char line[128];
    std::snprintf(line, sizeof line, "real-garages-vi: %u half-made vehicle(s) kept out of the title's search so far", n);
    g_api.log(VISE_LOG_INFO, line);
}

} // namespace

void vehicle_search_start(const vise::Host& api)
{
    g_api = api;
    vise_target_image_info_v1 image{};
    image.size = sizeof image;
    vise_handle_t h{};
    if (api.has_hooks() && api.target_image(&image) == VISE_OK && image.base_address) {
        const auto base = static_cast<uintptr_t>(image.base_address);
        if (rg::matches(base + kFilterRva, kFilterStart, sizeof kFilterStart) &&
            rg::matches(base + kLockRva, kLockStart, sizeof kLockStart) &&
            rg::matches(base + kPedPartRva, kPedPartStart, sizeof kPedPartStart) &&
            rg::matches(base + kSeatsRva, kSeatsStart, sizeof kSeatsStart) &&
            rg::matches(base + kOccupantRva, kOccupantStart, sizeof kOccupantStart)) {
            g_lock = reinterpret_cast<ComponentFn*>(base + kLockRva);
            g_ped_part = reinterpret_cast<ComponentFn*>(base + kPedPartRva);
            g_seats = reinterpret_cast<SeatsFn*>(base + kSeatsRva);
            g_occupant = reinterpret_cast<OccupantFn*>(base + kOccupantRva);
            if (api.register_hook(kFilterRva, &on_filter, &g_original, &h, std::span(kFilterStart).first(kMoved)) == VISE_OK) {
                api.register_tick(&on_tick, nullptr, &h);
                api.log(VISE_LOG_INFO, "real-garages-vi: half-made vehicles are kept out of the title's search");
                return;
            }
        }
    }
    api.log(VISE_LOG_WARN, "real-garages-vi: the title's vehicle search isn't where this build expects it; a delivery may "
                           "fail now and then");
}
