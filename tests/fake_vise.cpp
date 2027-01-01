// A stand-in for VISE, PengVIn and the title that runs the real plugin (port/) for tests/plugin.rs. The title's
// functions start with a jump to ours, as if another mod had hooked them; their own bytes are what PengVIn's
// original_bytes answers. Every case runs in a process of its own (the plugin's state is global).
#include "../port/platform.h"
#include "../port/ttpf.h"

#include <vise/game_ui.hpp>

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>
#include <filesystem>
#include <fstream>
#include <functional>
#include <limits>
#include <map>
#include <pthread.h>
#include <random>
#include <string>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <sys/wait.h>
#include <unistd.h>
#include <vector>

extern "C" {
int32_t rg_vehicle_picture(const uint32_t*, size_t, const char*, size_t, void*, void (*)(void*, const uint32_t*, uint32_t, uint32_t),
                           char*, size_t) noexcept;
vise_status_t VISE_CALL rg_vise_plugin_init(const vise_host_api_v1* host, vise_plugin_info_v1* info);
void VISE_CALL rg_vise_plugin_shutdown(const vise_host_api_v1* host);
}

namespace {

std::string log_text;
[[noreturn]] void fail(const std::string& why)
{
    (void)!write(3, why.data(), why.size());
    _exit(1);
}
#define CHECK(c)                                                            \
    do {                                                                    \
        if (!(c)) fail("line " + std::to_string(__LINE__) + ": " #c "\n" + log_text); \
    } while (0)

long skew = 0; // seconds the clock is ahead: see clock_gettime below

using Bytes = std::vector<uint8_t>;

// --- the title ----------------------------------------------------------------------------------------------------

constexpr uint64_t kArea = 0x05289370, kHandle = 0x007BA630, kStory = 0x05EA66C0, kLock = 0x04EB3780, kMods = 0x04E68150,
                   kTags = 0x04DB6340, kProps = 0x0034B9A0, kTagIndex = 0x032EBD00, kTagTest = 0x01A2A90, kRemove = 0x01D291E0,
                   kCreate = 0x04ABE250, kEntry = 0x04ED5A70, kAllows = 0x00BB45A0, kInfo = 0x000BF810, kStore = 0x04ABDC30,
                   kPartFind = 0x03D1E490, kPartTable = 0x0AB83EB8, kPartHeap = 0x0AB83EC0,
                   kPlate0 = 0x04EC8C40, kPlate1 = 0x0037D880, kPlate2 = 0x0047EB00, kPlate3 = 0x014F3860, kPlate4 = 0x03D3B2B0,
                   kPlate5 = 0x012941F0,
                   kStepper = 0x00D95330, kStep = 0x00D95960, kSetup = 0x0582FD40, kVeh = 0x00D35050,
                   kStored = 0x04501F40, kIsBike = 0x0213BE40,
                   kFilter = 0x04AAD3A0, kPedPart = 0x04DA10F0, kSeats = 0x04DB6280, kOccupant = 0x04DB6390;
constexpr size_t kImage = 0x0B000000;

// How the functions of build 1.0.2.1 start.
const std::map<uint64_t, Bytes> title_bytes{
    {kArea, {0x48, 0x83, 0xEC, 0x38, 0xC5, 0xF8, 0x28, 0x01, 0x48, 0x8D, 0x4C, 0x24, 0x20, 0xC5, 0xF8, 0x29, 0x01, 0xE8,
             0x1A, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x0F, 0x95, 0xC0}},
    {kHandle, {0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x96, 0xCC, 0xC7, 0xFF, 0x48, 0x85, 0xC0, 0x74, 0x1E, 0x48, 0x89, 0xC6,
               0x48, 0x8B, 0x00, 0xBA, 0xF1, 0xD2, 0x1D, 0x29}},
    {kStory, {0x48, 0x8B, 0x05, 0xD1, 0xE6, 0xF7, 0x03, 0x48, 0x85, 0xC0, 0x74, 0x08, 0x48, 0x8B, 0x80, 0x78, 0x01, 0x00,
              0x00, 0xC3, 0x31, 0xC0, 0xC3}},
    {kLock, {0xB8, 0x11, 0x05, 0x00, 0x00, 0x48, 0x8D, 0x15, 0x24, 0xBC, 0xD0, 0x05, 0xC4, 0xE2, 0x78, 0xF7, 0xC1, 0x4C,
             0x69, 0xC0, 0x38, 0x02, 0x00, 0x00}},
    {kMods, {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00}},
    {kTags, {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00}},
    {kProps, {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x3A, 0x81, 0xE1,
              0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D, 0x29, 0x26, 0x87, 0x0A, 0x48, 0x8B, 0x05, 0x2E, 0x26}},
    {kPartFind, {0x56, 0x57, 0x48, 0x8B, 0x05, 0x1F, 0x5A, 0xE6, 0x06, 0x48, 0x85, 0xC0}},
    {kPlate0, {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x04, 0x00, 0x75, 0x3A,
               0x81, 0xE1, 0xFF, 0xFF, 0x01, 0x00, 0x0F, 0xAF, 0x0D, 0x89, 0x53, 0xCF, 0x05}},
    {kPlate1, {0x48, 0x83, 0xE1, 0xF0, 0x48, 0x8B, 0x41, 0x28, 0x48, 0x85, 0xC0, 0x74, 0x12, 0x8B, 0x88, 0x54}},
    {kPlate2, {0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x48, 0x39, 0xD1, 0x74, 0x65, 0x44, 0x0F, 0xB6}},
    {kPlate3, {0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x90, 0x00, 0x00, 0x00, 0x48, 0xC7, 0x44, 0x24, 0x28, 0x04}},
    {kPlate4, {0x48, 0x83, 0xE1, 0xF0, 0x48, 0x8B, 0x41, 0x28, 0x48, 0x85, 0xC0, 0x74, 0x15, 0x49, 0x89, 0xD0}},
    {kPlate5, {0x48, 0x8B, 0x81, 0x88, 0x00, 0x00, 0x00, 0x48, 0x8D, 0x91, 0x80, 0x00, 0x00, 0x00, 0x48, 0x89}},
    {kStepper, {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
                0x48, 0x81, 0xEC, 0x48, 0x01, 0x00, 0x00, 0x48, 0x8D, 0x4C, 0x24, 0x28}},
    {kStep, {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53,
             0x48, 0x81, 0xEC, 0xB8, 0x02, 0x00, 0x00, 0xC5, 0x78, 0x29, 0xBC, 0x24}},
    {kSetup, {0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE, 0x41, 0xBA, 0xFF, 0xFF,
              0x01, 0x00, 0x48, 0x89, 0xD0, 0x31, 0xD2, 0xC5, 0xF8, 0x57, 0xC0, 0x44}},
    {kVeh, {0x56, 0x48, 0x83, 0xEC, 0x20, 0xE8, 0x76, 0x22, 0x70, 0xFF, 0x48, 0x85,
            0xC0, 0x74, 0x1E, 0x48, 0x89, 0xC6, 0x48, 0x8B, 0x00, 0xBA, 0xA9, 0xAA}},
    {kTagIndex, {0xB8, 0xFF, 0xFF, 0xFF, 0xFF, 0x85, 0xC9, 0x74, 0x19, 0x41, 0x89, 0xCA}},
    {kTagTest, {0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x8B, 0x05}},
    {kRemove, {0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xD3, 0x48, 0x89, 0xCE}},
    {kCreate, {0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC, 0x68, 0x08, 0x00, 0x00}},
    {kEntry, {0x41, 0x56, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x20, 0x89, 0xD7}},
    {kAllows, {0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8B, 0x41, 0x20, 0x48, 0x85, 0xC0, 0x74, 0x09, 0xF6, 0x80, 0x19,
               0x04, 0x00, 0x00, 0xC0}},
    {kInfo, {0x56, 0x57, 0x55, 0x53, 0x48, 0x85, 0xC9, 0x74, 0x4B, 0x44, 0x8B, 0x15}},
    {kStore, {0x56, 0x53, 0x48, 0x83, 0xEC, 0x38, 0x48, 0x8B, 0x01, 0x48, 0x8B, 0x49, 0x08, 0x48, 0x89, 0x44, 0x24, 0x28,
              0x48, 0x89, 0x4C, 0x24, 0x30, 0x48, 0x85, 0xC0, 0x74, 0x11}},
    {kStored, {0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE, 0x78, 0x37,
               0x48, 0x8D, 0x3D, 0x89, 0x25, 0x5D, 0x06, 0x48, 0x89, 0xF9, 0xE8, 0xE1, 0x2B, 0xB0, 0xFB, 0x48}},
    {kIsBike, {0x56, 0x48, 0x83, 0xEC, 0x20, 0x31, 0xD2, 0x45, 0x31, 0xC0, 0x31, 0xF6, 0xE8, 0xBF, 0x39, 0xF8,
               0xFD, 0x48, 0x85, 0xC0, 0x75, 0x08, 0x89, 0xF0, 0x48, 0x83, 0xC4, 0x20, 0x5E, 0xC3, 0x8A, 0x88}},
    {kFilter, {0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x78, 0x0F, 0xB6,
               0x81, 0xFA, 0x00, 0x00, 0x00, 0x44, 0x89, 0xC6, 0x89, 0xD3, 0x48, 0x89, 0xCF, 0x41, 0xF7, 0xC0, 0x00, 0x70,
               0x00, 0x00}},
    {kPedPart, {0x89, 0xC8, 0x25, 0x00, 0x00, 0x3E, 0x00, 0x3D, 0x00, 0x00, 0x06, 0x00, 0x75, 0x3A, 0x81, 0xE1, 0xFF, 0xFF,
                0x01, 0x00, 0x0F, 0xAF, 0x0D}},
    {kSeats, {0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x0C, 0x0F, 0xB6, 0x80, 0x3D,
              0x08, 0x00, 0x00, 0x48, 0x83, 0xC4, 0x28, 0xC3}},
    {kOccupant, {0x83, 0xFA, 0x0F, 0x77, 0x5F, 0x89, 0xD0, 0x8B, 0x54, 0x81, 0x44, 0x48, 0x81, 0xFA, 0xFF, 0xFF, 0x01, 0x00,
                 0x75, 0x03, 0x31, 0xC0, 0xC3}},
};
bool other_build = false;
uint8_t* image = nullptr;

struct Model {
    alignas(8) uint8_t raw[0x500]{};
    template <typename T>
    T& at(size_t offset) { return *reinterpret_cast<T*>(raw + offset); }
};
struct Vehicle {
    alignas(8) uint8_t raw[0x100]{};
    uint8_t handle[16]{};
    Model model;
    alignas(8) uint8_t lock[0x20]{}, mods[0x520]{}, tags[0x700]{}, props[0x500]{};
    alignas(8) uint8_t plate_comp[0x10]{}, plate_owner[0x20]{}, plate_data[0xB0]{};
    char plate_shown[16]{};
    uint32_t& lock_word(size_t offset) { return *reinterpret_cast<uint32_t*>(lock + offset); }
};
Vehicle cars[3];
std::string hex(const uint8_t* b)
{
    char out[33];
    for (int i = 0; i < 16; ++i) std::snprintf(out + 2 * i, 3, "%02X", b[i]);
    return out;
}

// As the title's own code may: every register an ms_abi function need not keep is lost.
#define LOSE_REGISTERS()                                                                                          \
    asm volatile("xor %%r8d,%%r8d; xor %%r9d,%%r9d; xor %%r10d,%%r10d; xor %%r11d,%%r11d; vpxor %%xmm0,%%xmm0,%%xmm0;" \
                 "vpxor %%xmm5,%%xmm5,%%xmm5" ::: "r8", "r9", "r10", "r11", "xmm0", "xmm5")

bool area_answer = false;
uint8_t* other_lock = nullptr; // answered in place of a vehicle's own
int originals = 0;
RG_MSABI bool title_area(const float*, int) { LOSE_REGISTERS(); ++originals; return area_answer; }
RG_MSABI void* title_handle(const void* h)
{
    LOSE_REGISTERS();
    for (auto& c : cars)
        if (std::memcmp(c.handle, h, 16) == 0) return c.raw;
    return nullptr;
}
Vehicle* by_id(uint32_t ecs) { return ecs >= 1 && ecs <= std::size(cars) ? &cars[ecs - 1] : nullptr; }
RG_MSABI uint8_t* title_lock(uint32_t ecs)
{
    LOSE_REGISTERS();
    return other_lock ? other_lock : by_id(ecs) ? by_id(ecs)->lock : nullptr;
}
RG_MSABI uint64_t title_mods(uint32_t ecs) { return by_id(ecs) ? reinterpret_cast<uint64_t>(by_id(ecs)->mods) : 0; }
RG_MSABI uint64_t title_tags(uint32_t ecs) { return by_id(ecs) ? reinterpret_cast<uint64_t>(by_id(ecs)->tags) : 0; }
RG_MSABI uint64_t title_props(uint32_t ecs) { return by_id(ecs) ? reinterpret_cast<uint64_t>(by_id(ecs)->props) : 0; }
uint64_t story_val = 0x0123456789ABCDEFull;
RG_MSABI uint64_t title_story() { LOSE_REGISTERS(); return story_val; }
int plate_builds = 0, plate_applies = 0;
RG_MSABI uint8_t* title_plate0(uint32_t ecs) { return by_id(ecs) ? by_id(ecs)->plate_comp : nullptr; }
RG_MSABI uint8_t* title_plate1(void* own)
{
    for (auto& c : cars)
        if (c.plate_owner == own) return c.plate_data;
    return nullptr;
}
RG_MSABI void* title_plate2(void* dst, const void* src)
{
    std::memcpy(dst, src, 16);
    return dst;
}
RG_MSABI void title_plate3(void* pd, uint32_t)
{
    ++plate_builds;
    for (auto& c : cars)
        if (c.plate_data == pd) {
            std::memset(c.plate_shown, 0, sizeof c.plate_shown);
            std::memcpy(c.plate_shown, c.plate_data + 0x90, 8);
        }
}
RG_MSABI void title_plate4(void*, void*) { ++plate_applies; }
RG_MSABI const char* title_plate5(void* pd)
{
    for (auto& c : cars)
        if (c.plate_data == pd) return c.plate_shown;
    return nullptr;
}
int perf_steps_needed = 2;
bool perf_empty_result = false;
RG_MSABI void title_stepper() { LOSE_REGISTERS(); ++originals; }
RG_MSABI void* title_veh(const uint8_t* h) { return title_handle(h); }
RG_MSABI void* title_setup(void* job, void*, uint32_t set, uint8_t stock, char)
{
    auto* b = static_cast<uint8_t*>(job);
    *reinterpret_cast<uint32_t*>(b + 0x40) = set;
    b[0x44] = stock;
    *reinterpret_cast<int32_t*>(b + 0x48) = 0;
    return job;
}
RG_MSABI uint8_t title_step(void* job)
{
    LOSE_REGISTERS();
    auto* b = static_cast<uint8_t*>(job);
    int32_t& n = *reinterpret_cast<int32_t*>(b + 0x48);
    if (++n < perf_steps_needed) return 0;
    const uint32_t set = *reinterpret_cast<uint32_t*>(b + 0x40);
    const uint8_t stock = b[0x44];
    const float base = stock ? 600.0f : 700.0f;
    const float off = set ? -50.0f : 0.0f;
    const float vals[6] = {base + off, 750.0f + off, 720.0f + off, 680.0f + off, 640.0f + off, 0.25f};
    std::memcpy(b + 0x08, vals, sizeof vals);
    const float raw = perf_empty_result ? 0.0f : 55.0f;
    std::memcpy(b + 0x20, &raw, 4);
    return 1;
}
RG_MSABI uint64_t title_tag_index(uint32_t, uint64_t, uint32_t, uint32_t tag) { return tag == 0x79FBB0C5 ? 37 : 0xFFFFFFFF; }
RG_MSABI int title_entry(void*, int type) { return type == 9 ? 2 : -1; }
RG_MSABI uint64_t title_allows(uint8_t*) { LOSE_REGISTERS(); ++originals; return 0; }
RG_MSABI uint64_t title_store(const uint64_t*, uint32_t flag) { LOSE_REGISTERS(); ++originals; return 100 + flag; }
// What the script of the Loadout's wheel asks: which vehicle you're at, then whether its model is a motorcycle.
struct Call {
    uint64_t* args;
    uint64_t* result;
};
int stored_car = -1;
RG_MSABI void title_stored(Call* call)
{
    LOSE_REGISTERS();
    ++originals;
    if (!call || !call->result) return;
    if (stored_car < 0) std::memset(call->result, 0, 16);
    else std::memcpy(call->result, cars[stored_car].handle, 16);
}
RG_MSABI uint64_t title_is_bike(uint64_t) { LOSE_REGISTERS(); ++originals; return 1; }
// The filter of the title's vehicle search: like the title's, it takes the components for granted.
struct Ped {
    alignas(8) uint8_t raw[0x100]{}, part[0x700]{};
} peds[2];
bool ped_whole = true;
const uint8_t* seated[2]{};
uint32_t seats = 2;
RG_MSABI uint8_t* title_ped_part(uint32_t ecs)
{
    LOSE_REGISTERS();
    return ecs == 0x60000 || (ecs == 0x60001 && ped_whole) ? peds[ecs & 1].part : nullptr;
}
RG_MSABI uint32_t title_seats(const uint8_t* vehicle) { LOSE_REGISTERS(); CHECK(vehicle == cars[0].raw); return seats; }
RG_MSABI const uint8_t* title_occupant(const uint8_t* list, uint32_t seat)
{
    LOSE_REGISTERS();
    CHECK(list == cars[0].lock + 0x40 && seat < std::size(seated));
    return seated[seat];
}
RG_MSABI bool title_filter(const uint8_t* vehicle, int model, uint32_t flags)
{
    LOSE_REGISTERS();
    ++originals;
    CHECK(vehicle == cars[0].raw);
    return model == 7 && flags == 0x1230567;
}
constexpr uint64_t kMule = 0x2E5F37F8732E594Full, kBenson = 0xB1AABBE379E6C06Bull;
Model mule, benson;
RG_MSABI uint8_t* title_info(uint64_t model, uint32_t*, char)
{
    return model == kMule ? mule.raw : model == kBenson ? benson.raw : nullptr;
}
Bytes request;
int32_t create_status = 5;
RG_MSABI uint32_t title_create(const uint8_t* r, const void* callbacks, int32_t* status)
{
    CHECK(callbacks);
    request.assign(r, r + 0xC0);
    *status = create_status;
    return create_status == 5 ? 3u : 0xFFFFFFFFu;
}
// What the title's removal calls: the owner of a vehicle, the script running, and the two steps.
struct {
    uint64_t start = 0;
    void** vtable = nullptr; // the object at +8
} owner_ext;
bool owned = false;
int script_a, script_b;
void* owner = &script_a;
std::vector<int> steps;
RG_MSABI void* title_find(void*, int id) { CHECK(id == 0x1234); return owned ? &owner_ext : nullptr; }
RG_MSABI void* title_owner(void*) { return owner; }
RG_MSABI void* title_running() { return &script_a; }
RG_MSABI void title_step1(void*) { steps.push_back(1); }
RG_MSABI void title_step2(void*, uint8_t) { steps.push_back(2); }
RG_MSABI void title_remove(void*, uint8_t) { steps.push_back(3); }

void jump_to(uint8_t* at, const void* fn) // jmp [rip+0]
{
    const uint8_t jump[] = {0xFF, 0x25, 0, 0, 0, 0};
    std::memcpy(at, jump, sizeof jump);
    std::memcpy(at + sizeof jump, &fn, sizeof fn);
}
void rel32(uint8_t* field, const uint8_t* to)
{
    const auto d = static_cast<int32_t>(to - (field + 4));
    std::memcpy(field, &d, 4);
}

void build_title()
{
    image = static_cast<uint8_t*>(mmap(nullptr, kImage, PROT_READ | PROT_WRITE | PROT_EXEC,
                                       MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0));
    CHECK(image != MAP_FAILED);
    const auto put = [](uint64_t rva, auto* fn) { jump_to(image + rva, reinterpret_cast<const void*>(fn)); };
    put(kHandle, title_handle);
    put(kStory, title_story);
    put(kLock, title_lock);
    put(kMods, title_mods);
    put(kTags, title_tags);
    put(kProps, title_props);
    put(kTagIndex, title_tag_index);
    put(kEntry, title_entry);
    put(kInfo, title_info);
    put(kCreate, title_create);
    put(kRemove, title_remove);
    put(kPlate0, title_plate0);
    put(kPlate1, title_plate1);
    put(kPlate2, title_plate2);
    put(kPlate3, title_plate3);
    put(kPlate4, title_plate4);
    put(kPlate5, title_plate5);
    put(kStep, title_step);
    put(kSetup, title_setup);
    put(kVeh, title_veh);
    put(kPedPart, title_ped_part);
    put(kSeats, title_seats);
    put(kOccupant, title_occupant);
    rel32(image + kTagTest + 8, image + 0x08566280);
    // the title's registry of tags
    static uint8_t registry[0x40], table[0x20];
    *reinterpret_cast<void**>(registry + 0x10) = table;
    *reinterpret_cast<void**>(image + 0x08566280) = registry;
    // the parts of the removal the plugin reads out of it
    uint8_t* const r = image + kRemove;
    r[0x11] = 0x8B; r[0x12] = 0x15; r[0x1A] = r[0x35] = r[0x42] = 0xE8; r[0x54] = 0xE9;
    uint8_t* const spare = image + 0x08000000; // the callees
    *reinterpret_cast<int32_t*>(spare) = 0x1234;
    const void* const callees[] = {reinterpret_cast<void*>(title_find), reinterpret_cast<void*>(title_running),
                                   reinterpret_cast<void*>(title_step1), reinterpret_cast<void*>(title_step2)};
    rel32(r + 0x13, spare);
    const size_t fields[] = {0x1B, 0x36, 0x43, 0x55};
    for (size_t i = 0; i < 4; ++i) {
        jump_to(spare + 16 * (i + 1), callees[i]);
        rel32(r + fields[i], spare + 16 * (i + 1));
    }
    static void* vtable[8];
    vtable[7] = reinterpret_cast<void*>(title_owner);
    owner_ext.vtable = vtable;

    for (uint32_t i = 0; i < std::size(cars); ++i) {
        auto& c = cars[i];
        std::memset(c.handle, static_cast<int>(0xA1 + i), 16);
        c.raw[0x30] = 2;
        *reinterpret_cast<uint8_t**>(c.raw + 0x20) = c.model.raw;
        *reinterpret_cast<uint32_t*>(c.raw + 0x9C) = i + 1;
        c.model.at<uint64_t>(0x60) = 0x1000 + i;
        c.model.at<uint32_t>(0x36C) = 0x55; // a trunk of its own
        *reinterpret_cast<void**>(c.plate_comp + 8) = c.plate_owner;
        static int dummy_font = 1;
        *reinterpret_cast<void**>(c.plate_data + 0x88) = &dummy_font;
    }
    *reinterpret_cast<const uint8_t**>(cars[0].lock + 8) = cars[0].raw;
    for (uint32_t i = 0; i < std::size(peds); ++i) {
        peds[i].raw[0x30] = 3;
        *reinterpret_cast<const uint8_t**>(peds[i].part + 0x650) = peds[i].raw;
        *reinterpret_cast<uint32_t*>(peds[i].raw + 0x9C) = 0x60000 + i;
    }
    for (auto [m, id] : {std::pair(&mule, kMule), std::pair(&benson, kBenson)}) {
        m->raw[0x99] = 5;
        m->at<uint64_t>(0x60) = id;
    }
}

// --- PengVIn ------------------------------------------------------------------------------------------------------

bool original_bytes(uintptr_t, uintptr_t at, uint8_t* out, size_t n)
{
    for (const auto& [rva, bytes] : title_bytes)
        if (at == reinterpret_cast<uintptr_t>(image) + rva && n <= bytes.size()) {
            std::memcpy(out, bytes.data(), n);
            if (other_build) out[1] ^= 1;
            return true;
        }
    return false;
}

bool query(uintptr_t, uintptr_t at, pengvin_memory_region_t* m)
{
    CHECK(m->size == sizeof *m);
    m->base = at & ~uintptr_t(0xFFF);
    m->region_size = 0x1000;
    unsigned char there = 0;
    const bool mapped = mincore(reinterpret_cast<void*>(m->base), 0x1000, &there) == 0;
    m->state = mapped ? PENGVIN_MEM_COMMIT : PENGVIN_MEM_FREE;
    m->protect = mapped ? 0x04 : 0;
    return true;
}

bool armored = false, everything_free = false;
double price_multiplier = 1.0;
std::vector<std::string> app_messages;
uint64_t frame_seq = 0;
bool frame_waits = false;
std::vector<uint8_t> frame_pixels(size_t(750) * 1300 * 4, 7);
int phone_running = 0;

bool guarded_fault = false;
bool fake_run_guarded(uintptr_t, pengvin_guarded_fn fn, uintptr_t arg, uint32_t* sig, uintptr_t* addr)
{
    if (guarded_fault) {
        if (sig) *sig = 11;
        if (addr) *addr = 0x10;
        return false;
    }
    fn(arg);
    return true;
}

const RgHost* rg_host()
{
    static pengvin_host_api_t pengvin{};
    pengvin.size = sizeof pengvin;
    pengvin.regions.query = query;
    pengvin.detours_more.original_bytes = original_bytes;
    pengvin.memory_ext.run_guarded = fake_run_guarded;
    static const RgHost host{
        sizeof(RgHost),
        &pengvin,
        [] { return armored; },
        [] { return everything_free; },
        [] { return price_multiplier; },
        [](const char* json, size_t len) { app_messages.emplace_back(json, len); },
        [](uint64_t* seq, uint32_t* wide, uint32_t* high) -> const uint8_t* {
            if (!frame_waits) return nullptr;
            frame_waits = false;
            *seq = ++frame_seq;
            *wide = 690 + uint32_t(frame_seq % 2);
            *high = 1206 + uint32_t(frame_seq);
            return frame_pixels.data();
        },
        [] { ++phone_running; },
        [] { --phone_running; },
        [](void* user, void (*take)(void*, const char*, size_t)) {
            for (const std::string_view one : {R"({"at":1,"of":2,"list":[]})", R"({"at":2,"of":2,"list":[]})"}) take(user, one.data(), one.size());
        },
    };
    return &host;
}

// --- VISE ---------------------------------------------------------------------------------------------------------

struct Event {
    std::string name, payload;
};
std::vector<Event> events;
struct Listener {
    std::string name;
    vise_event_fn fn;
    void* user;
};
std::vector<Listener> listeners;
std::vector<std::pair<vise_tick_fn, void*>> ticks;
struct Hook {
    void* detour;
    Bytes expected;
};
std::map<uint64_t, Hook> hooks;

std::string text(vise_str_view_t v) { return {v.data, v.len}; }
bool logged(const char* s) { return log_text.find(s) != std::string::npos; }

// PengVIn's detour chains move exactly the expected bytes: whole instructions, 5 to 32 bytes and no call. Knows the
// instructions these functions start with.
bool can_be_moved(const uint8_t* b, size_t n)
{
    static const std::vector<std::pair<Bytes, size_t>> known{
        {{0x41, 0x57}, 2}, {{0x41, 0x56}, 2}, {{0x41, 0x55}, 2}, {{0x41, 0x54}, 2},
        {{0x56}, 1}, {{0x57}, 1}, {{0x55}, 1}, {{0x53}, 1}, {{0x48, 0x83, 0xEC}, 4}, {{0x48, 0x81, 0xEC}, 7},
        {{0xC5, 0xF8, 0x28, 0x01}, 4},
        {{0x48, 0x8D, 0x4C, 0x24}, 5}, {{0xC5, 0xF8, 0x29, 0x01}, 4}, {{0x48, 0x8B, 0x41}, 4}, {{0x48, 0x85, 0xC0}, 3},
        {{0x74}, 2}, {{0xF6, 0x80}, 7}, {{0x48, 0x8B, 0x01}, 3}, {{0x48, 0x8B, 0x49}, 4}, {{0x48, 0x89, 0x44, 0x24}, 5},
        {{0x48, 0x89, 0x4C, 0x24}, 5},
    };
    size_t at = 0;
    while (at < n) {
        const auto it = std::find_if(known.begin(), known.end(), [&](const auto& k) {
            return at + k.first.size() <= n && std::equal(k.first.begin(), k.first.end(), b + at);
        });
        if (it == known.end()) return false;
        if (b[at] == 0x74 && at + 2 + b[at + 1] < n) return false; // a jump into the moved bytes
        at += it->second;
    }
    return at == n && n >= 5 && n <= 32;
}

vise_status_t VISE_CALL host_hook(void*, const vise_hook_desc_v1* d, vise_handle_t* h)
{
    CHECK(d->size == sizeof *d && d->flags == 0 && d->reserved == 0 && d->detour && d->original);
    const auto& own = title_bytes.at(d->target_rva);
    if (other_build || d->expected_len > own.size() || !std::equal(d->expected, d->expected + d->expected_len, own.begin()))
        return VISE_ERR_NOT_FOUND;
    if (!can_be_moved(d->expected, d->expected_len)) return VISE_ERR_NOT_SUPPORTED;
    CHECK(!hooks.count(d->target_rva));
    hooks[d->target_rva] = {d->detour, {d->expected, d->expected + d->expected_len}};
    *d->original = d->target_rva == kArea      ? reinterpret_cast<void*>(title_area)
                   : d->target_rva == kAllows  ? reinterpret_cast<void*>(title_allows)
                   : d->target_rva == kFilter  ? reinterpret_cast<void*>(title_filter)
                   : d->target_rva == kStepper ? reinterpret_cast<void*>(title_stepper)
                   : d->target_rva == kStored  ? reinterpret_cast<void*>(title_stored)
                   : d->target_rva == kIsBike  ? reinterpret_cast<void*>(title_is_bike)
                                               : reinterpret_cast<void*>(title_store);
    h->id = d->target_rva;
    return VISE_OK;
}

// What the title was asked for with a native: its arguments, and the 0x50 bytes the second one points at.
struct NativeAsked {
    uint64_t hash, inventory;
    Bytes request;
};
std::vector<NativeAsked> natives;
bool in_tick = false;

const vise_host_api_v1* vise_host()
{
    static const vise_host_api_v1 api = [] {
        vise_host_api_v1 a{};
        a.size = sizeof a;
        a.abi_major = VISE_ABI_MAJOR;
        a.abi_minor = VISE_ABI_MINOR;
        a.log = [](void*, vise_log_level_t, vise_str_view_t m) { log_text += text(m) + '\n'; };
        a.register_tick = [](void*, vise_tick_fn fn, void* user, vise_handle_t* h) {
            ticks.emplace_back(fn, user);
            h->id = ticks.size();
            return VISE_OK;
        };
        a.query_capability = [](void*, vise_str_view_t, int32_t* p) { *p = 1; return VISE_OK; };
        a.subscribe_event = [](void*, vise_str_view_t name, vise_event_fn fn, void* user, vise_handle_t* h) {
            listeners.push_back({text(name), fn, user});
            h->id = listeners.size();
            return VISE_OK;
        };
        a.emit_event = [](void*, vise_str_view_t name, vise_str_view_t payload, uint32_t) {
            events.push_back({text(name), text(payload)});
            return VISE_OK;
        };
        a.register_hook = host_hook;
        a.invoke_native = [](void*, uint64_t hash, vise_native_ctx_v1* c) {
            CHECK(in_tick && c->arg_count == 2);
            const auto* r = reinterpret_cast<const uint8_t*>(c->args[1]);
            natives.push_back({hash, c->args[0], Bytes(r, r + 0x50)});
            return VISE_OK;
        };
        a.target_image = [](void*, vise_target_image_info_v1* i) {
            i->base_address = reinterpret_cast<uint64_t>(image);
            return VISE_OK;
        };
        return a;
    }();
    return &api;
}

struct Picture {
    std::string name;
    uint64_t key;
    const void* pixels;
};
std::vector<Picture> pictures;
std::vector<uint64_t> released;
std::vector<uint64_t> in_use;

vise_status_t VISE_CALL picture_rgba(void*, const char* name, uint32_t w, uint32_t h, const uint8_t* pixels, size_t len, uint64_t* key)
{
    CHECK(w == 690 + frame_seq % 2 && h == 1206 + frame_seq && len == size_t(w) * h * 4 && pixels[0] == 7 && pixels[len - 1] == 7);
    *key = 0xAB00000000000000ull + pictures.size();
    pictures.push_back({name, *key, pixels});
    return VISE_OK;
}
vise_status_t VISE_CALL picture_release(void*, uint64_t key)
{
    if (std::find(in_use.begin(), in_use.end(), key) != in_use.end()) return VISE_ERR_UNAVAILABLE;
    released.push_back(key);
    return VISE_OK;
}

// --- the cases ----------------------------------------------------------------------------------------------------

void start()
{
    build_title();
    rg_set_host(rg_host());
    vise_plugin_info_v1 info{};
    CHECK(rg_vise_plugin_init(vise_host(), &info) == VISE_OK);
}
void tick()
{
    in_tick = true;
    for (const auto& [fn, user] : ticks) fn(user, 0.016);
    in_tick = false;
}
void send(const std::string& name, const std::string& payload)
{
    int heard = 0;
    for (const auto& l : listeners)
        if (l.name == name) {
            l.fn(l.user, {name.data(), name.size()}, {payload.data(), payload.size()});
            ++heard;
        }
    CHECK(heard == 1);
}
// The payload of the last such event, which is then forgotten; "" when there was none.
std::string heard(const std::string& name)
{
    std::string found;
    std::erase_if(events, [&](const Event& e) {
        if (e.name == name) found = e.payload;
        return e.name == name;
    });
    return found;
}
template <typename Fn>
Fn* hooked(uint64_t rva)
{
    CHECK(hooks.count(rva));
    return reinterpret_cast<Fn*>(hooks[rva].detour);
}
bool area(float x, float y, float z, int type = 77)
{
    const float at[4]{x, y, z, 0};
    return hooked<RG_MSABI bool(const float*, int)>(kArea)(at, type);
}
std::string list(const char* key, std::initializer_list<int> which)
{
    std::string s = std::string("\"") + key + "\":[";
    for (const int i : which) s += (s.back() == '[' ? "\"" : ",\"") + hex(cars[i].handle) + "\"";
    return s + "]";
}

void everything_is_put_in_place()
{
    start();
    CHECK(hooks.size() == 7 && hooks.count(kStored) && hooks.count(kIsBike) && hooks.count(kFilter) && hooks.count(kArea) && hooks.count(kAllows) && hooks.count(kStore) &&
          hooks.count(kStepper));
    CHECK(heard("rgvi.jammer.ready") == R"({"version":"1.0.0"})");
    CHECK(heard("rgvi.loadout.ready") ==
          R"({"version":"2.14.0","on":true,"parts":true,"armored_vehicles":false,"everything_free":false,"price_multiplier":1.0000,"keeps":true,"items":true})");
    CHECK(heard("rgvi.perf.ready") == R"({"version":"1.0.0","on":true})");
    CHECK(phone_running == 1 && !logged("isn't") && !logged("aren't"));
    // a script that starts later asks
    send("rgvi.jammer.hello", "{}");
    send("rgvi.loadout.hello", "{}");
    send("rgvi.perf.hello", "{}");
    CHECK(!heard("rgvi.jammer.ready").empty() && !heard("rgvi.loadout.ready").empty() && !heard("rgvi.perf.ready").empty());
    // and hears of the custom vehicles, every part in its order
    events.clear();
    send("rgvi.loadout.hello", "{}");
    std::string parts;
    for (const auto& e : events) if (e.name == "rgvi.vehicles") parts += e.payload;
    CHECK(parts == R"({"at":1,"of":2,"list":[]}{"at":2,"of":2,"list":[]})");
}

void other_bytes_leave_the_title_alone()
{
    other_build = true;
    start();
    CHECK(hooks.empty() && heard("rgvi.jammer.ready").empty());
    CHECK(heard("rgvi.loadout.ready").find(R"("on":false,"parts":false)") != std::string::npos);
    CHECK(heard("rgvi.perf.ready") == R"({"version":"1.0.0","on":false})");
    send("rgvi.loadout", "{" + list("cars", {0}) + "}");
    send("rgvi.create.preset", R"({"preset":"12345678","x":1,"y":2,"z":3,"h":0})");
    send("rgvi.delete", R"({"car":")" + hex(cars[0].handle) + "\"}");
    send("rgvi.car.preset", R"({"car":")" + hex(cars[0].handle) + "\"}");
    send("rgvi.untag", R"({"car":")" + hex(cars[0].handle) + R"(","tag":"79FBB0C5","on":false})");
    send("rgvi.plate", R"({"car":")" + hex(cars[0].handle) + R"(","text":"ABC 123"})");
    send("rgvi.story.ask", "{}");
    send("rgvi.perf.ask", R"({"car":")" + hex(cars[0].handle) + R"(","id":4})");
    tick();
    CHECK(cars[0].lock_word(0x14) == 0 && request.empty() && steps.empty());
    CHECK(heard("rgvi.create.done").find("\"result\":-1") != std::string::npos);
    CHECK(heard("rgvi.deleted").find("\"result\":-1") != std::string::npos);
    CHECK(heard("rgvi.plate.done").find("\"result\":-1") != std::string::npos);
    CHECK(heard("rgvi.story") == R"({"id":"0000000000000000"})");
    CHECK(heard("rgvi.perf.done") == R"({"id":4,"ok":false})");
}

// Calls `fn(a, b)` in the title's convention and tells whether the registers it must keep were kept.
bool keeps_registers(void* fn, uint64_t a, uint64_t b)
{
    alignas(16) uint64_t in[2 * 10], out[2 * 10]{};
    for (int i = 0; i < 20; ++i) in[i] = 0x1111111111111111ull * static_cast<uint64_t>(i % 14 + 1);
    uint64_t rsi = 0xAAAA5555, rdi = 0xBBBB6666;
    asm volatile("movaps 0(%[in]),%%xmm6; movaps 16(%[in]),%%xmm7; movaps 32(%[in]),%%xmm8; movaps 48(%[in]),%%xmm9;"
                 "movaps 64(%[in]),%%xmm10; movaps 80(%[in]),%%xmm11; movaps 96(%[in]),%%xmm12; movaps 112(%[in]),%%xmm13;"
                 "movaps 128(%[in]),%%xmm14; movaps 144(%[in]),%%xmm15;"
                 "mov %%rsp,%%r14; sub $256,%%rsp; and $-16,%%rsp; sub $32,%%rsp; call *%[fn]; mov %%r14,%%rsp;"
                 "movaps %%xmm6,0(%[out]); movaps %%xmm7,16(%[out]); movaps %%xmm8,32(%[out]); movaps %%xmm9,48(%[out]);"
                 "movaps %%xmm10,64(%[out]); movaps %%xmm11,80(%[out]); movaps %%xmm12,96(%[out]); movaps %%xmm13,112(%[out]);"
                 "movaps %%xmm14,128(%[out]); movaps %%xmm15,144(%[out])"
                 : "+S"(rsi), "+D"(rdi), "+c"(a), "+d"(b)
                 : [in] "r"(in), [out] "r"(out), [fn] "r"(fn)
                 : "rax", "r8", "r9", "r10", "r11", "r14", "xmm0", "xmm1", "xmm2", "xmm3", "xmm4", "xmm5", "xmm6", "xmm7", "xmm8",
                   "xmm9", "xmm10", "xmm11", "xmm12", "xmm13", "xmm14", "xmm15", "memory", "cc");
    return rsi == 0xAAAA5555 && rdi == 0xBBBB6666 && std::memcmp(in, out, sizeof in) == 0;
}

void detours_keep_the_titles_registers()
{
    start();
    send("rgvi.jammer", R"({"on":true,"x":0,"y":0,"z":0,"r":10,"ix":50,"iy":50,"iz":0})");
    send("rgvi.own", "{" + list("cars", {0, 1, 2}) + "}");
    const float near[4]{}, inside[4]{50, 50, 0, 0};
    const uint64_t other[2]{1, 2};
    const auto u = [](const void* p) { return reinterpret_cast<uint64_t>(p); };
    CHECK(keeps_registers(hooks[kArea].detour, u(near), 77) && keeps_registers(hooks[kArea].detour, u(inside), 77));
    CHECK(keeps_registers(hooks[kStore].detour, u(other), 0) && keeps_registers(hooks[kStore].detour, u(cars[2].handle), 0));
    CHECK(keeps_registers(hooks[kAllows].detour, u(cars[0].raw), 0));
    CHECK(originals == 4);
    CHECK(keeps_registers(hooks[kFilter].detour, u(cars[0].raw), 7) && originals == 5);
    CHECK(keeps_registers(hooks[kStepper].detour, 0, 0) && originals == 6);
    // a Sunshine motorcycle, so both go all the way through
    send("rgvi.loadout", "{" + list("bikes", {1}) + "}");
    stored_car = 1;
    uint64_t found[2]{};
    Call call{nullptr, found};
    CHECK(keeps_registers(hooks[kStored].detour, u(&call), 0) && originals == 7);
    CHECK(keeps_registers(hooks[kIsBike].detour, 0x1001, 0) && originals == 7); // answered for the title
    CHECK(keeps_registers(hooks[kIsBike].detour, 0x1001, 0) && originals == 8);
}

void the_jammer_answers_in_its_zone()
{
    start();
    CHECK(!area(0, 0, 0));
    send("rgvi.jammer", R"({"on":true,"x":100.5,"y":-20,"z":3,"r":12,"ix":900,"iy":900,"iz":-40})");
    CHECK(area(100, -10, 3) && area(905, 900, -40) && !area(100, 0, 3));
    CHECK(!area(100, -10, 3, 76));
    CHECK(originals == 5);
    tick();
    CHECK(heard("rgvi.jammer.state") == R"({"jammed":true})");
    tick();
    CHECK(heard("rgvi.jammer.state").empty());
    skew += 2;
    tick();
    CHECK(heard("rgvi.jammer.state") == R"({"jammed":false})");
    area_answer = true; // the title's own yes stays
    CHECK(area(5000, 0, 0) && area(5000, 0, 0, 3));
    area_answer = false;
    send("rgvi.jammer", R"({"on":false})");
    CHECK(!area(100, -10, 3));
    // no zone without a sensible size
    send("rgvi.jammer", R"({"on":true,"x":0,"y":0,"z":0,"r":5000})");
    send("rgvi.jammer", R"({"on":true,"x":0,"y":0,"r":5})");
    CHECK(!area(0, 0, 0));
}

void a_zone_not_renewed_is_dropped()
{
    start();
    const std::string zone = R"({"on":true,"x":0,"y":0,"z":0,"r":10})";
    send("rgvi.jammer", zone);
    skew += 4;
    tick();
    CHECK(area(0, 0, 0));
    send("rgvi.jammer", zone);
    skew += 4;
    tick();
    CHECK(area(0, 0, 0));
    skew += 2;
    tick();
    CHECK(!area(0, 0, 0) && logged("zone dropped"));
}

void half_made_vehicles_are_not_searched()
{
    start();
    const auto filter = hooked<RG_MSABI bool(const uint8_t*, int, uint32_t)>(kFilter);
    const auto ask = [&](int model = 7) { return filter(cars[0].raw, model, 0x1230567); };
    CHECK(ask() && !ask(8) && originals == 2); // the title's own answers, with everything it was asked
    seated[1] = peds[1].raw;
    CHECK(ask() && originals == 3);
    tick();
    CHECK(!logged("so far"));
    ped_whole = false; // someone in it is half gone
    CHECK(!ask() && originals == 3);
    tick();
    CHECK(logged("1 half-made vehicle(s)"));
    cars[0].raw[0xFA] = 5; // the title says no by its state, before it looks further
    ask();
    CHECK(originals == 4);
    CHECK(!filter(cars[0].raw, 7, 0x1000) && originals == 4); // unless it's asked for such ones
    cars[0].raw[0xFA] = 0;
    originals = 3;
    ped_whole = true;
    *reinterpret_cast<const uint8_t**>(peds[1].part + 0x650) = nullptr;
    CHECK(!ask() && originals == 3);
    seats = 1; // not in one of its seats
    CHECK(ask() && originals == 4);
    seats = 2;
    peds[1].raw[0x30] = 4; // not a ped: the title doesn't look further
    CHECK(ask() && originals == 5);
    *reinterpret_cast<uint32_t*>(cars[0].raw + 0x9C) = 0; // no lock component
    CHECK(!ask() && originals == 5);
    *reinterpret_cast<uint32_t*>(cars[0].raw + 0x9C) = 1;
    *reinterpret_cast<const uint8_t**>(cars[0].lock + 8) = nullptr;
    CHECK(!ask() && originals == 5);
}

void sunshine_vehicles_are_not_stored()
{
    start();
    const auto store = hooked<RG_MSABI uint64_t(const uint64_t*, uint32_t)>(kStore);
    const auto ask = [&](int car) { return store(reinterpret_cast<const uint64_t*>(cars[car].handle), 7); };
    CHECK(ask(0) == 107);
    send("rgvi.own", "{" + list("cars", {0, 2}) + "}");
    CHECK(ask(0) == 0 && ask(1) == 107 && ask(2) == 0 && store(nullptr, 1) == 101);
    send("rgvi.own", R"({"cars":[]})");
    CHECK(ask(0) == 107 && logged("asked 2 time(s)"));
}

void vehicles_get_the_loadout()
{
    start();
    cars[0].lock_word(0x18) = 0x1;
    cars[2].raw[0x30] = 1; // no vehicle
    send("rgvi.loadout", "{" + list("cars", {0, 2}) + "," + list("bikes", {1}) + "}");
    CHECK(cars[0].lock_word(0x14) == 0x20000 && cars[0].lock_word(0x18) == 0x2009);
    CHECK(cars[1].lock_word(0x14) == 0x20000 && cars[1].lock_word(0x18) == 0x2000);
    CHECK(cars[2].lock_word(0x14) == 0 && logged("Loadout on 2 Sunshine"));
    CHECK(cars[0].model.at<uint32_t>(0x36C) == 0x55); // it had a trunk
    send("rgvi.loadout", R"({"cars":["zz",")");
    send("rgvi.loadout", "");
}

void a_custom_vehicles_trunk_can_show_nothing()
{
    start();
    cars[0].lock_word(0x18) = 0x9; // the title gave it a crate
    cars[1].lock_word(0x18) = 0x8;
    send("rgvi.loadout", "{" + list("bare", {0}) + "," + list("hide", {1}) + "}");
    CHECK(cars[0].lock_word(0x14) == 0x20000 && cars[0].lock_word(0x18) == 0x2081); // the Loadout without a crate or a tarp
    CHECK(cars[1].lock_word(0x14) == 0 && cars[1].lock_word(0x18) == 0x80 && logged("Loadout on 1 Sunshine"));
}

void motorcycles_get_a_wheel_with_clothes()
{
    start();
    const auto stored = hooked<RG_MSABI void(Call*)>(kStored);
    const auto is_bike = hooked<RG_MSABI uint64_t(uint64_t)>(kIsBike);
    uint64_t found[2]{};
    Call call{nullptr, found};
    const auto at = [&](int car) { stored_car = car; stored(&call); };
    at(1);
    CHECK(std::memcmp(found, cars[1].handle, 16) == 0 && is_bike(0x1001) == 1); // not one of ours yet
    send("rgvi.loadout", "{" + list("cars", {0}) + "," + list("bikes", {1}) + "}");
    at(1);
    CHECK(is_bike(0x1001) == 0 && is_bike(0x1001) == 1); // the one question right after it
    at(1);
    CHECK(is_bike(0x1002) == 1 && is_bike(0x1001) == 1); // another model was asked about first
    at(1);
    skew += 1;
    CHECK(is_bike(0x1001) == 1); // too late to be the wheel
    at(0);
    CHECK(is_bike(0x1000) == 1); // a car
    at(1);
    at(-1);
    CHECK(is_bike(0x1001) == 1); // at nothing any more
    at(1);
    uint64_t elsewhere = 0;
    pthread_t other;
    struct Ask { decltype(is_bike) fn; uint64_t* out; } ask{is_bike, &elsewhere};
    CHECK(pthread_create(&other, nullptr, [](void* a) -> void* {
        const auto* q = static_cast<Ask*>(a);
        *q->out = q->fn(0x1001);
        return nullptr;
    }, &ask) == 0 && pthread_join(other, nullptr) == 0);
    CHECK(elsewhere == 1 && is_bike(0x1001) == 0); // another thread's question isn't the wheel's
    Call empty{nullptr, nullptr};
    at(1);
    stored(&empty);
    stored(nullptr);
    CHECK(is_bike(0x1001) == 1);
    cars[1].raw[0x30] = 1; // its handle names no vehicle now
    at(1);
    CHECK(is_bike(0x1001) == 1);
    send("rgvi.loadout", "{" + list("cars", {0}) + "}");
    CHECK(logged("a wheel with clothes"));
}

void loot_goes_into_a_trunk()
{
    start();
    const auto add = [](const char* inventory, const char* quantity, const std::string& parent) {
        send("rgvi.item.add", std::string(R"({"inventory":")") + inventory + R"(","parent":")" + parent +
                                  R"(","slot":"11223344","item":"0CA7F00D","quantity":")" + quantity + "\"}");
    };
    const std::string parent = hex(cars[0].handle);
    add("A2000001", "00000005", parent);
    CHECK(natives.empty()); // only in a tick
    add("A2000002", "00000001", parent); // one at a time
    tick();
    tick();
    CHECK(natives.size() == 1 && natives[0].hash == 0x89A26B655BE4EE2Cull && natives[0].inventory == 0xA2000001);
    const Bytes& r = natives[0].request;
    const auto word = [&](size_t offset) { uint32_t v; std::memcpy(&v, r.data() + offset, 4); return v; };
    CHECK(word(0x08) == 0x9E01FDAB && word(0x24) == 0x0CA7F00D && word(0x28) == 5 && word(0x3C) == 0x11223344 &&
          word(0x40) == 0 && word(0x48) == 0 && std::memcmp(r.data() + 0x2C, cars[0].handle, 16) == 0);
    uint64_t type = 0;
    std::memcpy(&type, r.data(), 8);
    CHECK(reinterpret_cast<const uint64_t*>(type)[2] == 0xD21B3990DF027728ull);
    // never the player's inventory, no odd amounts, no half an id
    add("A1000001", "00000005", parent);
    add("A2000001", "00000000", parent);
    add("A2000001", "FFFFFFFF", parent);
    add("A2000001", "00000005", "12");
    send("rgvi.item.add", "");
    tick();
    CHECK(natives.size() == 1);
}

void a_model_without_a_trunk_is_lent_one()
{
    start();
    for (auto& c : cars) c.model.at<uint32_t>(0x36C) = 0, c.lock_word(0x18) = 0x20;
    cars[1].model.raw[0x419] = 0x40; // no trunk door to speak of
    cars[2].model.raw[0x419] = 0x80; // big
    send("rgvi.loadout", "{" + list("cars", {0, 1, 2}) + "}");
    CHECK(cars[0].model.at<uint32_t>(0x36C) == 0x471A534F && cars[0].lock_word(0x18) == 0x2008);
    CHECK(cars[1].model.at<uint32_t>(0x36C) == 0 && cars[1].lock_word(0x18) == 0x2028);
    CHECK(cars[2].model.at<uint32_t>(0x36C) == 0x16E0A2E5);
}

void big_models_are_allowed_while_named()
{
    start();
    const auto allows = [](int car) { return hooked<RG_MSABI uint64_t(uint8_t*)>(kAllows)(cars[car].raw); };
    cars[0].model.raw[0x419] = 0x80;
    CHECK(allows(0) == 0);
    send("rgvi.loadout", "{" + list("cars", {0, 1}) + "}");
    CHECK(allows(0) == 1 && allows(1) == 0);
    skew += 6;
    CHECK(allows(0) == 0);
}

void models_without_a_size_get_one()
{
    benson.at<uint32_t>(0x138) = 0x5A35C197; // the title gave it one
    start();
    skew += 2;
    tick();
    CHECK(mule.at<uint32_t>(0x138) == 0xF8C87D86 && benson.at<uint32_t>(0x138) == 0x5A35C197);
    CHECK(logged("gave 1 models"));
}

void a_changed_setting_is_told()
{
    start();
    (void)heard("rgvi.loadout.ready");
    tick();
    CHECK(heard("rgvi.loadout.ready").empty());
    armored = true;
    price_multiplier = 0.5;
    rg_settings_changed();
    CHECK(heard("rgvi.loadout.ready").empty()); // on the script thread only
    tick();
    CHECK(heard("rgvi.loadout.ready").find(R"("armored_vehicles":true,"everything_free":false,"price_multiplier":0.5000)") != std::string::npos);
    tick();
    CHECK(heard("rgvi.loadout.ready").empty());
    // out-of-range, non-finite, and -0.0 multipliers are validated and normalized
    for (const double bad : {-1.0, 25.0, std::numeric_limits<double>::quiet_NaN(), std::numeric_limits<double>::infinity()}) {
        price_multiplier = bad;
        rg_settings_changed();
        tick();
        CHECK(heard("rgvi.loadout.ready").find(R"("price_multiplier":1.0000)") != std::string::npos);
    }
    price_multiplier = -0.0;
    rg_settings_changed();
    tick();
    CHECK(heard("rgvi.loadout.ready").find(R"("price_multiplier":0.0000)") != std::string::npos);
    price_multiplier = 10.0;
    rg_settings_changed();
    tick();
    CHECK(heard("rgvi.loadout.ready").find(R"("price_multiplier":10.0000)") != std::string::npos);
}

void a_preset_is_built()
{
    start();
    const std::string ask = R"({"preset":"0CA7F00D","x":10.5,"y":-20,"z":3,"h":1.25})";
    send("rgvi.create.preset", ask);
    CHECK(heard("rgvi.create.done") == R"({"result":1,"status":5,"preset":"0CA7F00D"})");
    CHECK(*reinterpret_cast<uint64_t*>(&request[0]) == 0x0CA7F00D);
    const auto* f = reinterpret_cast<const float*>(&request[0x20]);
    CHECK(f[0] == 10.5f && f[1] == -20 && f[2] == 3 && f[4] == 1.25f && request[0x46] == 1);
    create_status = 1;
    send("rgvi.create.preset", ask);
    CHECK(heard("rgvi.create.done") == R"({"result":0,"status":1,"preset":"0CA7F00D"})");
    request.clear();
    send("rgvi.create.preset", R"({"preset":"0CA7F00D","x":10.5,"y":-20,"z":3})");
    CHECK(request.empty() && heard("rgvi.create.done").find("\"result\":-1") != std::string::npos);
}

void a_vehicle_nobody_holds_is_removed()
{
    start();
    const std::string car = R"({"car":")" + hex(cars[1].handle) + "\"}";
    const auto result = [&](int n) { return heard("rgvi.deleted") == car.substr(0, car.size() - 1) + ",\"result\":" + std::to_string(n) + "}"; };
    send("rgvi.delete", car);
    CHECK(result(2) && steps == std::vector<int>({1, 2}));
    owned = true; // by the script that runs
    send("rgvi.delete", car);
    CHECK(result(1) && steps == std::vector<int>({1, 2, 3}));
    owner = &script_b;
    send("rgvi.delete", car);
    CHECK(result(3) && steps.size() == 3);
    send("rgvi.delete", R"({"car":"00000000000000000000000000000000"})");
    CHECK(heard("rgvi.deleted").find("\"result\":0") != std::string::npos);
}

void a_vehicles_preset_is_read()
{
    start();
    *reinterpret_cast<uint32_t*>(cars[1].mods + 0x2E4) = 0xBEEF1234;
    send("rgvi.car.preset", R"({"car":")" + hex(cars[1].handle) + "\"}");
    CHECK(heard("rgvi.car.preset.done") == R"({"car":")" + hex(cars[1].handle) + R"(","preset":"BEEF1234"})");
    auto& word = *reinterpret_cast<uint32_t*>(cars[1].tags + 0x680 + 4);
    word = 0xFF;
    const std::string untag = R"({"car":")" + hex(cars[1].handle) + R"(","tag":"79FBB0C5","on":)";
    send("rgvi.untag", untag + "false}");
    CHECK(word == 0xDF && heard("rgvi.untagged") == R"({"result":1,"tag":"79FBB0C5"})");
    send("rgvi.untag", untag + "true}");
    CHECK(word == 0xFF);
}

void story_id_is_reported()
{
    start();
    send("rgvi.story.ask", "{}");
    CHECK(heard("rgvi.story") == R"({"id":"0123456789ABCDEF"})");
    story_val = 0;
    send("rgvi.story.ask", "{}");
    CHECK(heard("rgvi.story") == R"({"id":"0000000000000000"})");
}

void no_plate_holder_hides_the_tail()
{
    start();
    alignas(8) static uint8_t table[0x30]{}, heap[0x200]{}, link[0x30]{}, effect[0x30]{};
    static uint32_t offsets[1]{0x40};
    static uint8_t* links[1]{link};
    static uint32_t orig_name[1]{0x40DB2A2F};
    table[0x20] = 1;
    *reinterpret_cast<int32_t*>(table + 0x14) = 1;
    *reinterpret_cast<const uint32_t**>(table + 0x18) = offsets;
    uint8_t* entry = heap + 0x40;
    entry[0x19] = 1;
    *reinterpret_cast<uint32_t*>(entry + 0x20) = 0x91532B00;
    *reinterpret_cast<uint32_t*>(entry + 0x2C) = 1;
    *reinterpret_cast<uint8_t***>(entry + 0x30) = links;
    *reinterpret_cast<uint32_t*>(link + 0x20) = 0x7349C5DA;
    *reinterpret_cast<uint8_t**>(link + 0x10) = effect;
    *reinterpret_cast<uint32_t*>(effect + 0x08) = 0x7349C5DA;
    *reinterpret_cast<uint32_t*>(effect + 0x10) = 1;
    *reinterpret_cast<uint32_t*>(effect + 0x14) = 1;
    *reinterpret_cast<uint32_t**>(effect + 0x18) = orig_name;
    *reinterpret_cast<uint8_t**>(image + kPartTable) = table;
    *reinterpret_cast<uint8_t**>(image + kPartHeap) = heap;
    skew += 2;
    tick();
    const uint32_t* names = *reinterpret_cast<uint32_t**>(effect + 0x18);
    CHECK(names != orig_name && *reinterpret_cast<uint32_t*>(effect + 0x14) == 20 &&
          *reinterpret_cast<uint32_t*>(effect + 0x10) == 20 && names[0] == 0x40DB2A2F && names[1] == 0xDCD805B7);
    CHECK(logged("No Plate Holder is ready"));
}

// The title's list of parts with the chassis whose third link is the record of the doors in a vehicle's paint.
struct Doors {
    alignas(8) uint8_t table[0x30]{}, heap[0x200]{}, link[3][0x30]{}, record[0x30]{};
    uint32_t offsets[1]{0x40};
    uint8_t* links[3]{link[0], reinterpret_cast<uint8_t*>(0x123450), link[2]}; // the second leads nowhere
    uint8_t own[2]{59, 60};
    Doors()
    {
        table[0x20] = 1;
        *reinterpret_cast<int32_t*>(table + 0x14) = 1;
        *reinterpret_cast<const uint32_t**>(table + 0x18) = offsets;
        uint8_t* entry = heap + 0x40;
        entry[0x19] = 1;
        *reinterpret_cast<uint32_t*>(entry + 0x20) = 0xFD02C3A6;
        *reinterpret_cast<uint32_t*>(entry + 0x2C) = 3;
        *reinterpret_cast<uint8_t***>(entry + 0x30) = links;
        *reinterpret_cast<uint32_t*>(link[0] + 0x20) = 0x12345678;
        *reinterpret_cast<uint32_t*>(link[2] + 0x20) = 0xAE3016CC;
        *reinterpret_cast<uint8_t**>(link[2] + 0x10) = record;
        *reinterpret_cast<uint32_t*>(record + 0x08) = 0xAE3016CC;
        *reinterpret_cast<uint32_t*>(record + 0x10) = 0x87C4912B;
        *reinterpret_cast<uint32_t*>(record + 0x18) = 2;
        *reinterpret_cast<uint32_t*>(record + 0x1C) = 2;
        *reinterpret_cast<uint8_t**>(record + 0x20) = own;
        *reinterpret_cast<uint8_t**>(image + kPartTable) = table;
        *reinterpret_cast<uint8_t**>(image + kPartHeap) = heap;
    }
    const uint8_t* pieces() const { return *reinterpret_cast<uint8_t* const*>(record + 0x20); }
    uint32_t count() const { return *reinterpret_cast<const uint32_t*>(record + 0x1C); }
};

void door_paint_covers_the_rear_doors()
{
    start();
    static Doors d;
    skew += 2;
    tick();
    CHECK(d.count() == 4 && *reinterpret_cast<uint32_t*>(d.record + 0x18) == 4);
    CHECK(d.pieces()[0] == 59 && d.pieces()[1] == 60 && d.pieces()[2] == 63 && d.pieces()[3] == 64);
    CHECK(logged("covers the rear doors"));
    log_text.clear();
    skew += 2;
    tick();
    CHECK(d.count() == 4 && log_text.empty()); // done once
}

void another_door_record_is_left_alone()
{
    start();
    static Doors d;
    d.own[1] = 61;
    skew += 2;
    tick();
    CHECK(d.count() == 2 && d.pieces() == d.own && logged("AE3016CC isn't as expected"));
    d.own[1] = 60;
    skew += 2;
    tick();
    CHECK(d.count() == 2); // not tried again
}

void loose_cargo_is_turned_back_on()
{
    start();
    cars[0].props[0x4A9] = 0x81;
    cars[0].tags[0x5F2] = 1;
    send("rgvi.cargo", R"({"car":")" + hex(cars[0].handle) + "\"}");
    CHECK(cars[0].props[0x4A9] == 0x01 && cars[0].tags[0x5F2] == 0 && logged("loose cargo"));
    log_text.clear();
    send("rgvi.cargo", R"({"car":")" + hex(cars[0].handle) + "\"}");
    CHECK(!logged("loose cargo"));
}

void custom_plates_are_set_and_read()
{
    start();
    const std::string c0 = hex(cars[0].handle);
    send("rgvi.plate", R"({"car":")" + c0 + R"(","text":"SUN 6"})");
    CHECK(heard("rgvi.plate.done") == R"({"car":")" + c0 + R"(","result":1})");
    CHECK(std::memcmp(cars[0].mods + 0x508, "SUN 6   ", 8) == 0 && (cars[0].mods[0x510] & 1) == 1);
    CHECK(plate_builds == 1 && plate_applies == 1);
    send("rgvi.plate.ask", R"({"car":")" + c0 + "\"}");
    CHECK(heard("rgvi.plate.text") == R"({"car":")" + c0 + R"(","shown":"SUN 6   ","kept":"SUN 6   "})");
    // invalid characters are rejected
    send("rgvi.plate", R"({"car":")" + c0 + R"(","text":"BAD!"})");
    CHECK(heard("rgvi.plate.done") == R"({"car":")" + c0 + R"(","result":-1})");
    // no plate font: kept in mods, result 0
    *reinterpret_cast<void**>(cars[1].plate_data + 0x88) = nullptr;
    const std::string c1 = hex(cars[1].handle);
    send("rgvi.plate", R"({"car":")" + c1 + R"(","text":"NOPLATE"})");
    CHECK(heard("rgvi.plate.done") == R"({"car":")" + c1 + R"(","result":0})");
    CHECK(std::memcmp(cars[1].mods + 0x508, "NOPLATE ", 8) == 0);
}

void performance_is_measured()
{
    start();
    const auto stepper = hooked<RG_MSABI void()>(kStepper);
    const std::string c0 = hex(cars[0].handle);
    send("rgvi.perf.ask", R"({"car":")" + c0 + R"(","id":1})");
    for (int i = 0; i < 8; ++i) stepper();
    tick();
    const std::string done = heard("rgvi.perf.done");
    CHECK(done.find(R"({"id":1,"ok":true,"now":[700.000,750.000,720.000,680.000,640.000,0.250])") == 0);
    CHECK(done.find(R"("off":[650.000,700.000,670.000,630.000,590.000,0.250])") != std::string::npos);
    CHECK(done.find(R"("stock":[600.000,750.000,720.000,680.000,640.000,0.250])") != std::string::npos);
    CHECK(done.find(R"("stock_off":[550.000,700.000,670.000,630.000,590.000,0.250])") != std::string::npos);
    // unknown vehicle fails immediately
    send("rgvi.perf.ask", R"({"car":"00000000000000000000000000000000","id":2})");
    CHECK(heard("rgvi.perf.done") == R"({"id":2,"ok":false})");
    // timeout if stepper never runs
    send("rgvi.perf.ask", R"({"car":")" + c0 + R"(","id":3})");
    skew += 5;
    tick();
    CHECK(heard("rgvi.perf.done") == R"({"id":3,"ok":false})");
    // empty measurement (kRawSpeed == 0) returns ok:false
    perf_empty_result = true;
    send("rgvi.perf.ask", R"({"car":")" + c0 + R"(","id":4})");
    for (int i = 0; i < 8; ++i) stepper();
    tick();
    CHECK(heard("rgvi.perf.done") == R"({"id":4,"ok":false})");
    perf_empty_result = false;
    // exceeding kMaxSteps (400) returns ok:false
    perf_steps_needed = 500;
    send("rgvi.perf.ask", R"({"car":")" + c0 + R"(","id":5})");
    for (int i = 0; i < 402; ++i) stepper();
    tick();
    CHECK(heard("rgvi.perf.done") == R"({"id":5,"ok":false})");
    perf_steps_needed = 2;
    // a new ask replaces an unfinished one
    send("rgvi.perf.ask", R"({"car":")" + c0 + R"(","id":6})");
    stepper();
    send("rgvi.perf.ask", R"({"car":")" + c0 + R"(","id":7})");
    for (int i = 0; i < 8; ++i) stepper();
    tick();
    CHECK(heard("rgvi.perf.done").find(R"({"id":7,"ok":true)") == 0);
    // a caught fault in g_step disables performance cleanly (BROKEN)
    guarded_fault = true;
    send("rgvi.perf.ask", R"({"car":")" + c0 + R"(","id":8})");
    stepper();
    tick();
    CHECK(heard("rgvi.perf.done") == R"({"id":8,"ok":false})");
    CHECK(heard("rgvi.perf.ready") == R"({"version":"1.0.0","on":false})");
    CHECK(logged("performance test failed"));
    guarded_fault = false;
}

void addresses_that_lead_nowhere_are_left_alone()
{
    start();
    other_lock = reinterpret_cast<uint8_t*>(0x123450);
    send("rgvi.loadout", "{" + list("cars", {0}) + "}");
    CHECK(cars[0].lock_word(0x14) == 0);
    other_lock = nullptr;
    *reinterpret_cast<uintptr_t*>(cars[1].raw + 0x20) = 0x123456; // no model there
    send("rgvi.loadout", "{" + list("cars", {0, 1}) + "}");
    CHECK(cars[0].lock_word(0x14) == 0x20000 && cars[1].lock_word(0x14) == 0x20000);
}

void pictures_go_to_the_phone()
{
    start();
    tick();
    CHECK(pictures.empty());
    for (int i = 0; i < 5; ++i) {
        frame_waits = true;
        tick();
        tick();
    }
    CHECK(pictures.size() == 5 && released.empty());
    CHECK(pictures[0].name == "rgvi_frame_1" && pictures[1].name == "rgvi_frame_2" && pictures[2].name == "rgvi_frame_0" &&
          pictures[3].name == "rgvi_frame_1");
    CHECK(heard("rgvi_phone.host") == R"({"t":"frame","key":"0xAB00000000000004","name":"rgvi_frame_2","w":691,"h":1211,"seq":5})");
    // the app was put away: the three that are left go
    send("rgvi_phone.to_host", R"({"t":"free"})");
    CHECK(released.empty() && app_messages.empty());
    tick();
    std::sort(released.begin(), released.end());
    CHECK(released == std::vector<uint64_t>({pictures[2].key, pictures[3].key, pictures[4].key}));
    tick();
    CHECK(released.size() == 3);
}

void pictures_in_use_are_released_later()
{
    start();
    frame_waits = true;
    tick();
    in_use = {pictures[0].key};
    send("rgvi_phone.to_host", R"({"t":"free"})");
    tick();
    CHECK(released.empty());
    in_use.clear();
    tick();
    CHECK(released == std::vector<uint64_t>({pictures[0].key}));
}

void messages_go_to_the_app()
{
    start();
    send("rgvi_phone.to_host", R"({"t":"open","app":"sunshine"})");
    send("rgvi_phone.to_host", "");
    CHECK(app_messages.size() >= 1 && app_messages[0] == R"({"t":"open","app":"sunshine"})");
    const std::string reply = R"({"t":"apps"})";
    CHECK(rg_phone_emit(reply.data(), reply.size()) && heard("rgvi_phone.host") == reply);
}

// The smallest store the reader takes: one picture, 128 x 128 and all red, in one chunk that isn't packed.
std::string red_store(const char* name)
{
    std::string s(512 + 0x10000, '\0');
    const auto put = [&s](size_t at, auto v) { std::memcpy(&s[at], &v, sizeof v); };
    std::memcpy(&s[0], "RDS5", 4);
    put(4, uint32_t{2});                      // chunks, with the end
    put(16, uint32_t{1});                     // the index, in 256 bytes
    put(0x18, uint32_t{2});                   // the chunk: from 512
    put(0x20, uint32_t{(512 + 0x10000) >> 8}); // its end in the file
    put(0x24, uint32_t{4});                   // and unpacked: 64 KiB
    std::memcpy(&s[256], "ETPF", 4);
    put(264, uint32_t{1});
    put(272, uint32_t{127 | 127 << 14});
    put(276, uint32_t{1 | 71 << 3 | 1 << 21}); // one level, BC1, flat
    put(288, ttpf::name64(name));
    for (size_t at = 512; at < s.size(); at += 8) put(at, uint64_t{0xF800});
    return s;
}

void a_vehicles_picture_is_read()
{
    const auto file = std::filesystem::temp_directory_path() / ("rgvi-store-" + std::to_string(std::random_device{}()));
    const std::string path = file.string();
    const std::vector<uint32_t> store(path.begin(), path.end());
    std::vector<uint32_t> pixels;
    char why[100] = "";
    const auto ask = [&](const std::string& model) {
        const auto take = [](void* user, const uint32_t* p, uint32_t w, uint32_t h) {
            static_cast<std::vector<uint32_t>*>(user)->assign(p, p + size_t{w} * h);
        };
        why[0] = 0;
        return rg_vehicle_picture(store.data(), store.size(), model.data(), model.size(), &pixels, take, why, sizeof why);
    };
    CHECK(ask("taco") == 2 && why[0]);
    std::ofstream(file, std::ios::binary) << std::string(1000, 'x');
    CHECK(ask("taco") == 2 && why[0]);
    std::ofstream(file, std::ios::binary) << red_store("grid_sml_l_veh_taco_truck");
    const int32_t taco = ask("taco"), other = ask("banshee");
    std::error_code gone;
    std::filesystem::remove(file, gone);
    CHECK(taco == 0 && other == 1);
    CHECK(pixels == std::vector<uint32_t>(128 * 128, 0xFFFF0000));
}

void nothing_runs_after_the_end()
{
    start();
    send("rgvi.jammer", R"({"on":true,"x":0,"y":0,"z":0,"r":10})");
    rg_vise_plugin_shutdown(vise_host());
    CHECK(phone_running == 0);
    CHECK(!rg_phone_emit("{}", 2));
    events.clear();
    // a call already on its way into a detour
    CHECK(area(0, 0, 0) && events.empty());
}

const std::map<std::string, void (*)()> cases{
#define CASE(f) {#f, f}
    CASE(everything_is_put_in_place),
    CASE(other_bytes_leave_the_title_alone),
    CASE(detours_keep_the_titles_registers),
    CASE(the_jammer_answers_in_its_zone),
    CASE(a_zone_not_renewed_is_dropped),
    CASE(half_made_vehicles_are_not_searched),
    CASE(sunshine_vehicles_are_not_stored),
    CASE(vehicles_get_the_loadout),
    CASE(a_custom_vehicles_trunk_can_show_nothing),
    CASE(motorcycles_get_a_wheel_with_clothes),
    CASE(loot_goes_into_a_trunk),
    CASE(a_model_without_a_trunk_is_lent_one),
    CASE(big_models_are_allowed_while_named),
    CASE(models_without_a_size_get_one),
    CASE(a_changed_setting_is_told),
    CASE(a_preset_is_built),
    CASE(a_vehicle_nobody_holds_is_removed),
    CASE(a_vehicles_preset_is_read),
    CASE(story_id_is_reported),
    CASE(no_plate_holder_hides_the_tail),
    CASE(door_paint_covers_the_rear_doors),
    CASE(another_door_record_is_left_alone),
    CASE(loose_cargo_is_turned_back_on),
    CASE(custom_plates_are_set_and_read),
    CASE(performance_is_measured),
    CASE(addresses_that_lead_nowhere_are_left_alone),
    CASE(pictures_go_to_the_phone),
    CASE(pictures_in_use_are_released_later),
    CASE(messages_go_to_the_app),
    CASE(a_vehicles_picture_is_read),
    CASE(nothing_runs_after_the_end),
};

} // namespace

// The plugin's clock (port/platform.cpp), which a case can put ahead.
extern "C" int clock_gettime(clockid_t which, timespec* t) noexcept
{
    const long done = syscall(SYS_clock_gettime, which, t);
    if (done == 0) t->tv_sec += skew;
    return static_cast<int>(done);
}

extern "C" __attribute__((visibility("default"))) int vise_core_get_gameui_api(void* out, uint32_t size)
{
    vise_gameui_api_v1 api{};
    api.size = sizeof api;
    api.available = 1;
    api.picture_rgba = picture_rgba;
    api.picture_release = picture_release;
    if (size < sizeof api) return 0;
    std::memcpy(out, &api, sizeof api);
    return 1;
}

// Null when the case passed, else why it did not.
extern "C" const char* rg_test(const char* name)
{
    static thread_local std::string why;
    const auto it = cases.find(name);
    if (it == cases.end()) return "no such case";
    int p[2];
    if (pipe(p) != 0) return "pipe";
    const pid_t child = fork();
    if (child == 0) {
        dup2(p[1], 3);
        it->second();
        _exit(0);
    }
    close(p[1]);
    why.clear();
    char buf[4096];
    for (ssize_t n; (n = read(p[0], buf, sizeof buf)) > 0;) why.append(buf, static_cast<size_t>(n));
    close(p[0]);
    int status = 0;
    waitpid(child, &status, 0);
    if (WIFEXITED(status) && WEXITSTATUS(status) == 0) return nullptr;
    if (why.empty()) why = "ended with status " + std::to_string(status);
    return why.c_str();
}
