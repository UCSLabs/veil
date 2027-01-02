use super::*;
use crate::parts::layout::Form;
use crate::parts::testing::{Bench, Node, named};
use crate::screens::prejoin::preview::Device;

fn shown(devices: &Devices) -> Vec<Node> {
    let mut bench = Bench::new(Form::Phone, false);
    let mut app = VeilApp::open(&bench.ctx, None, None, false);
    app.name = String::from("Jo");
    bench.nodes(|ui| draw(&mut app, ui, true, devices))
}

#[test]
fn without_permission_it_offers_to_ask_and_still_joins() {
    let found = shown(&Devices {
        camera: Device::Denied,
        mic: Device::Denied,
    });
    named(&found, "Veil can't use your camera or microphone");
    named(&found, "No camera or microphone");
    assert!(named(&found, "Allow").rect.height() >= 44.0);
    assert!(!named(&found, "Start call").disabled);
}

#[test]
fn a_device_that_does_not_work_looks_off() {
    let failed = || Device::Failed(String::from("capture failed: open"));
    let found = shown(&Devices {
        camera: failed(),
        mic: Device::On,
    });
    named(&found, "Veil can't use your camera");
    named(&found, "capture failed: open");
    assert!(!found.iter().any(|node| node.name == "Allow"));
    assert_eq!(named(&found, "Camera").toggled, Some(false));
    assert_eq!(named(&found, "Microphone").toggled, Some(true));
    named(&found, "Joining as Jo");

    let found = shown(&Devices {
        camera: Device::Off,
        mic: failed(),
    });
    named(&found, "capture failed: open");
    named(&found, "Veil can't use your microphone");
    assert_eq!(named(&found, "Microphone").toggled, Some(false));
}

#[test]
fn one_missing_permission_does_not_blame_the_other_device() {
    let has = |found: &[Node], name: &str| found.iter().any(|node| node.name == name);
    let found = shown(&Devices {
        camera: Device::Denied,
        mic: Device::On,
    });
    named(&found, "Veil can't use your camera");
    named(&found, "Joining as Jo");
    named(&found, "Allow");
    assert_eq!(named(&found, "Microphone").toggled, Some(true));
    assert!(!has(&found, "No camera or microphone"));

    let found = shown(&Devices {
        camera: Device::On,
        mic: Device::Denied,
    });
    named(&found, "Veil can't use your microphone");
    named(&found, "Allow");
    assert_eq!(named(&found, "Camera").toggled, Some(true));
    assert!(!has(&found, "No camera or microphone"));
    assert!(!has(&found, "Veil can't use your camera"));
}

#[test]
fn everything_pressed_is_large_enough_for_a_thumb() {
    let found = shown(&Devices {
        camera: Device::Denied,
        mic: Device::Denied,
    });
    for name in [
        "Home",
        "Microphone",
        "Camera",
        "Effects",
        "Options",
        "Switch camera",
        "Allow",
        "Start call",
    ] {
        let size = named(&found, name).rect.size();
        assert!(size.x >= 44.0 && size.y >= 44.0, "{name}: {size:?}");
    }
}
