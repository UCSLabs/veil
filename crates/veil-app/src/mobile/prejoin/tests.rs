use super::*;
use crate::parts::layout::Form;
use crate::parts::testing::{Bench, Node, named};
use crate::screens::prejoin::preview::Device;

fn shown(devices: &Devices) -> Vec<Node> {
    let mut bench = Bench::new(Form::Phone, false);
    let mut app = VeilApp::open(&bench.ctx, None, None, false);
    crate::i18n::set_current(crate::i18n::Lang::En);
    app.name = String::from("Jo");
    bench.nodes(|ui| draw(&mut app, ui, true, devices))
}

#[test]
fn without_permission_it_offers_to_ask_and_still_joins() {
    let found = shown(&Devices {
        camera: Device::Off,
        mic: Device::Off,
        ask: true,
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
        ask: false,
    });
    named(&found, "Veil can't use your camera");
    assert_eq!(named(&found, "Camera").toggled, Some(false));
    assert_eq!(named(&found, "Microphone").toggled, Some(true));
    named(&found, "Joining as Jo");

    let found = shown(&Devices {
        camera: Device::Off,
        mic: failed(),
        ask: false,
    });
    named(&found, "Veil can't use your microphone");
    assert_eq!(named(&found, "Microphone").toggled, Some(false));
}

#[test]
fn everything_pressed_is_large_enough_for_a_thumb() {
    let found = shown(&Devices {
        camera: Device::Off,
        mic: Device::Off,
        ask: true,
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
