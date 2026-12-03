//! #251: running devices list first in each platform, the rest after, each group keeping its listed order.

use super::{Device, DeviceKind, DeviceState, Listing, Platform};

fn device(id: &str, state: DeviceState) -> Device {
    Device {
        id: id.into(),
        name: id.into(),
        platform: Platform::Ios,
        os_version: None,
        state,
        kind: DeviceKind::Simulator,
    }
}

#[test]
fn running_devices_come_first_in_listed_order() {
    use DeviceState::{Booted, Booting, Offline, Shutdown};
    let listing = Listing {
        ios: Ok(vec![
            device("a", Shutdown),
            device("b", Booted),
            device("c", Offline),
            device("d", Booting),
            device("e", Booted),
        ]),
        android: Ok(vec![device("x", Shutdown), device("y", Booted)]),
    }
    .running_first();
    let ids = |r: &Result<Vec<Device>, super::Error>| -> Vec<String> {
        r.as_ref()
            .expect("listed")
            .iter()
            .map(|d| d.id.clone())
            .collect()
    };
    assert_eq!(ids(&listing.ios), ["b", "d", "e", "a", "c"]);
    assert_eq!(ids(&listing.android), ["y", "x"]);
}
