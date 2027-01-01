//! The plugin (port/) against the fake VISE, PengVIn and title of tests/fake_vise.cpp.

use std::ffi::{CStr, CString, c_char};

// Links the crate, whose Rust side the plugin's objects do not need.
use real_garages_vi as _;

unsafe extern "C" {
    fn rg_test(name: *const c_char) -> *const c_char;
}

fn run(case: &str) {
    let name = CString::new(case).unwrap();
    // SAFETY: the case runs in a child process; the answer lives until this thread's next call.
    let failure = unsafe { rg_test(name.as_ptr()) };
    if !failure.is_null() {
        let why = unsafe { CStr::from_ptr(failure) }.to_string_lossy();
        panic!("{case}: {why}");
    }
}

macro_rules! cases {
    ($($name:ident),* $(,)?) => {
        $(#[test]
        fn $name() {
            run(stringify!($name));
        })*
    };
}

cases!(
    everything_is_put_in_place,
    other_bytes_leave_the_title_alone,
    detours_keep_the_titles_registers,
    the_jammer_answers_in_its_zone,
    a_zone_not_renewed_is_dropped,
    half_made_vehicles_are_not_searched,
    sunshine_vehicles_are_not_stored,
    vehicles_get_the_loadout,
    a_custom_vehicles_trunk_can_show_nothing,
    motorcycles_get_a_wheel_with_clothes,
    loot_goes_into_a_trunk,
    a_model_without_a_trunk_is_lent_one,
    big_models_are_allowed_while_named,
    models_without_a_size_get_one,
    a_changed_setting_is_told,
    a_preset_is_built,
    a_vehicle_nobody_holds_is_removed,
    a_vehicles_preset_is_read,
    story_id_is_reported,
    no_plate_holder_hides_the_tail,
    door_paint_covers_the_rear_doors,
    another_door_record_is_left_alone,
    loose_cargo_is_turned_back_on,
    custom_plates_are_set_and_read,
    performance_is_measured,
    addresses_that_lead_nowhere_are_left_alone,
    pictures_go_to_the_phone,
    pictures_in_use_are_released_later,
    messages_go_to_the_app,
    a_vehicles_picture_is_read,
    nothing_runs_after_the_end,
);
