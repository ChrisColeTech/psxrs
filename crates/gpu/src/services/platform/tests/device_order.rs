#![allow(clippy::expect_used)]

//! The order an index counts devices in. The last test is opt-in (`PSXRS_VULKAN=1`).

use super::{Place, physical_at};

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
