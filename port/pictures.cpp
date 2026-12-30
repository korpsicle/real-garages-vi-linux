// The title's own studio pictures of its vehicles, for the app (src/phone/pictures.rs). None are shipped: those shown are
// read from the player's own copy, data/ttdb/ui/ttdb_ui.ttpf, which is only read. Nothing of the title is hooked or changed.
//
// The reader is ttpf.cpp from Kerosene (MIT, LICENSE-Kerosene.txt; a port of bcpack-rs, its notices are in the file), and
// the pictures with a name of their own are from Kerosene's vpreview.cpp.
#include "ttpf.h"

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <string>

namespace {

// The title's names that aren't GRID_SML_L_VEH_<MODEL> (Kerosene): spelled with an underscore, or only as one of the
// model's presets
constexpr const char* kNames[][2] = {
    {"cometretro", "COMET_RETRO"}, {"italirsx", "ITALI_RSX"}, {"wymankitcar", "WYMAN_KITCAR"}, {"216cstreamer", "216C_STREAMER"},
    {"comet7", "COMET7_EXCON_MOTEL_SALTON_PRESET1"}, {"gauntlet5", "GAUNTLET5_EXCON_SHIPPINGCONTAINER_PRESET1"},
    {"tulip2", "TULIP2_CMP_S4S_IMPORTGARAGE_PRESET01"}, {"baller8", "BALLER8_UNIQUE_WASHINGTONBEACH_BLACK_PRESET1"},
    {"coastguard", "COASTGUARD_POLICE"}, {"polmav", "POLMAV_UNIQUE_POLICESPECIAL_PRESET1"}, {"digger", "DIGGER_BUCKET"},
    {"taco", "TACO_TRUCK"}, {"inflatableflamingo", "FLAMINGO"},
};

uint64_t key_of(const std::string& model)
{
    std::string name = model; // (the key is of the lower-case name)
    for (const auto& n : kNames)
        if (model == n[0]) name = n[1];
    return ttpf::name64("GRID_SML_L_VEH_" + name);
}

void tell(char* why, size_t size, const std::string& text)
{
    if (!size) return;
    const size_t n = std::min(text.size(), size - 1);
    std::memcpy(why, text.data(), n);
    why[n] = 0;
}

} // namespace

// The picture of a model from the store at `store` (its path, one number a character), handed to `take` as 0xAARRGGBB,
// row by row, good for that call only. 0: taken; 1: the title has no picture of it; 2: the store can't be opened;
// 3: the picture can't be read. `why` says so in words. From any thread but the title's: it reads a file.
extern "C" int32_t rg_vehicle_picture(const uint32_t* store, size_t store_len, const char* model, size_t model_len, void* user,
                                      void (*take)(void* user, const uint32_t* pixels, uint32_t wide, uint32_t high), char* why,
                                      size_t why_size) noexcept
{
    try {
        std::string reason;
        if (!ttpf::isOpen() && !ttpf::open(std::wstring(store, store + store_len), &reason)) {
            tell(why, why_size, reason);
            return 2;
        }
        const uint64_t key = key_of(std::string(model, model_len));
        if (!ttpf::has(key)) return 1;
        ttpf::Picture pic;
        if (!ttpf::decode(key, &pic, 1, &reason) || pic.width <= 0 || pic.height <= 0
            || pic.bgra.size() < static_cast<size_t>(pic.width) * static_cast<size_t>(pic.height)) {
            tell(why, why_size, reason);
            return 3;
        }
        take(user, pic.bgra.data(), static_cast<uint32_t>(pic.width), static_cast<uint32_t>(pic.height));
        return 0;
    } catch (...) {
        tell(why, why_size, "out of memory");
        return 3;
    }
}
