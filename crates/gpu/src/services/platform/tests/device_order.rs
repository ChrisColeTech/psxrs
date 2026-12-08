#![allow(clippy::expect_used)]

//! The order an index counts devices in. The last test is opt-in (`PSXRS_VULKAN=1`).

use super::{Place, physical_at};
#[cfg(not(target_os = "macos"))]
use super::{index_on_bus, parse_bus};

fn at(other: bool, bus: u32) -> Place {
    Place {
        other,
        unplaced: false,
        domain: 0,
        bus,
        device: 0,
        function: 0,
        listed: 0,
    }
}

#[test]
fn a_device_with_no_pci_address_comes_after_every_placed_one_in_the_loaders_order() {
    let unplaced = |listed| Place {
        unplaced: true,
        listed,
        ..at(true, 0)
    };
    let mut listed = [unplaced(2), at(true, 7), unplaced(0), at(false, 3)];
    listed.sort();
    assert_eq!(
        listed,
        [at(false, 3), at(true, 7), unplaced(0), unplaced(2)]
    );
}

#[test]
fn discrete_gpus_come_first_by_bus_whatever_the_loader_lists_first() {
    // As the loader listed them here once the display moved: bus 4 first, then 2, then Intel.
    let mut listed = [at(false, 4), at(false, 2), at(true, 0)];
    listed.sort();
    assert_eq!(listed, [at(false, 2), at(false, 4), at(true, 0)]);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn psxrs_gpu_bus_is_one_or_two_hex_digits_and_bus_04_when_unset() {
    assert_eq!(parse_bus(None).ok(), Some(4));
    assert_eq!(parse_bus(Some("02")).ok(), Some(2));
    assert_eq!(parse_bus(Some(" 4 ")).ok(), Some(4));
    assert_eq!(parse_bus(Some("0a")).ok(), Some(10));
    for refused in ["", "bus 02", "100", "0x2", "-1"] {
        let error = parse_bus(Some(refused)).expect_err(refused).to_string();
        assert!(error.contains("PSXRS_GPU_BUS"), "{error}");
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn a_bus_names_the_discrete_gpu_on_it_and_nothing_else() {
    let mut unplaced = at(false, 6);
    unplaced.unplaced = true;
    let places = [at(false, 2), at(false, 4), at(true, 5), unplaced];
    assert_eq!(index_on_bus(&places, 2), Some(0));
    assert_eq!(index_on_bus(&places, 4), Some(1));
    // An integrated GPU, an unplaced one and an empty bus are never chosen.
    assert_eq!(index_on_bus(&places, 5), None);
    assert_eq!(index_on_bus(&places, 6), None);
    assert_eq!(index_on_bus(&places, 3), None);
}

#[test]
fn an_integrated_gpu_on_a_lower_bus_is_still_after_the_discrete_ones() {
    assert!(at(false, 9) < at(true, 0));
}

#[test]
fn every_device_is_placed_and_the_order_is_the_documented_one() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    // SAFETY: ash loads the process Vulkan loader and owns its function table.
    let entry = unsafe { ash::Entry::load() }.expect("loader");
    let application = ash::vk::ApplicationInfo::default().api_version(ash::vk::API_VERSION_1_3);
    let create = ash::vk::InstanceCreateInfo::default().application_info(&application);
    // SAFETY: create points to live values.
    let instance = unsafe { entry.create_instance(&create, None) }.expect("instance");
    // SAFETY: instance is live.
    let count = unsafe { instance.enumerate_physical_devices() }
        .expect("devices")
        .len();
    let placed: Result<Vec<Place>, _> = (0..count)
        .map(|index| physical_at(&instance, index).map(|(_, place)| place))
        .collect();
    // SAFETY: nothing made from the instance is still alive.
    unsafe { instance.destroy_instance(None) };
    let places = placed.unwrap_or_else(|error| panic!("{error}"));
    println!("devices in index order: {places:?}");
    assert!(places.windows(2).all(|pair| pair[0] < pair[1]));
}
