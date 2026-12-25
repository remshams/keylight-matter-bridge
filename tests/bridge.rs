//! Black-box tests: the compiled bridge between fake lights and a Matter controller.

mod support;

use rs_matter::dm::clusters::app::on_off::OnOffClient;
use rs_matter::dm::clusters::decl::basic_information::BasicInformationClient;
use rs_matter::dm::clusters::decl::bridged_device_basic_information::BridgedDeviceBasicInformationClient;
use rs_matter::dm::clusters::decl::color_control::ColorControlClient;
use rs_matter::dm::clusters::decl::descriptor::DescriptorClient;
use rs_matter::dm::clusters::decl::identify::IdentifyClient;
use rs_matter::dm::clusters::decl::level_control::LevelControlClient;
use rs_matter::tlv::Nullable;

use support::bridge::Bridge;
use support::home::{Home, eventually, pair};
use support::light::{FakeLight, state};

/// The endpoint numbers of the first two lights.
const FIRST: u16 = 2;
const SECOND: u16 = 3;

/// What Home shows about a light.
#[derive(Debug, PartialEq, Eq)]
struct Shown {
    on: bool,
    level: u8,
    mireds: u16,
}

async fn shown(home: &Home, light: u16) -> Shown {
    let on = home.talk().await.on_off().on_off_read(light);
    let on = on.await.unwrap();
    let level = home.talk().await.level_control().current_level_read(light);
    let level = level.await.unwrap().into_option().unwrap();
    let color = home.talk().await;
    let mireds = color.color_control().color_temperature_mireds_read(light);
    let mireds = mireds.await.unwrap();
    Shown { on, level, mireds }
}

async fn reachable(home: &Home, light: u16) -> bool {
    let info = home.talk().await.bridged_device_basic_information();
    info.reachable_read(light).await.unwrap()
}

async fn switch(home: &Home, light: u16, on: bool) {
    let switch = home.talk().await.on_off();
    if on {
        switch.on(light).await.unwrap();
    } else {
        switch.off(light).await.unwrap();
    }
}

async fn set_level(home: &Home, light: u16, level: u8) {
    let request = home.talk().await.level_control();
    request
        .move_to_level_with_on_off(light, |request| {
            request
                .level(level)?
                .transition_time(Nullable::some(0))?
                .options_mask(Default::default())?
                .options_override(Default::default())?
                .end()
        })
        .await
        .unwrap();
}

async fn set_mireds(home: &Home, light: u16, mireds: u16) {
    fade_to_mireds(home, light, mireds, 0).await;
}

async fn fade_to_mireds(home: &Home, light: u16, mireds: u16, tenths_of_seconds: u16) {
    let request = home.talk().await.color_control();
    request
        .move_to_color_temperature(light, |request| {
            request
                .color_temperature_mireds(mireds)?
                .transition_time(tenths_of_seconds)?
                .options_mask(Default::default())?
                .options_override(Default::default())?
                .end()
        })
        .await
        .unwrap();
}

/// Switches off a light without power until the bridge has tried it. The bridge drops a change
/// that arrives while a read fails. Home switches it on in between, because it doesn't send
/// "off" twice.
async fn try_to_switch_off(home: &Home, endpoint: u16, light: &FakeLight, bridge: &Bridge) {
    until(async || {
        switch(home, endpoint, true).await;
        switch(home, endpoint, false).await;
        until_tried(light).await;
        bridge.log().contains("could not set it to off")
    })
    .await;
}

/// Waits until the bridge has nothing left to send to a light without power. It sends one
/// request after the other: perhaps a read that was under way, then the change, then a read.
async fn until_tried(light: &FakeLight) {
    let unanswered = light.unanswered();
    until(async || light.unanswered() >= unanswered + 3).await;
}

async fn until(mut condition: impl AsyncFnMut() -> bool) {
    eventually(async || condition().await.then_some(())).await;
}

#[test]
fn home_finds_a_dimmable_white_light_behind_the_bridge() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, _| {
        let bridge = home.talk().await.basic_information();
        let vendor = bridge.vendor_name_read_with(0, |name| name.map(String::from));
        assert_eq!(vendor.await.unwrap().unwrap(), "keylight-matter-bridge");
        let bridge = home.talk().await.basic_information();
        let product = bridge.product_name_read_with(0, |name| name.map(String::from));
        assert_eq!(product.await.unwrap().unwrap(), "Key Light Bridge");
        let bridge = home.talk().await.basic_information();
        let version = bridge.software_version_string_read_with(0, |v| v.map(String::from));
        assert_eq!(version.await.unwrap().unwrap(), env!("CARGO_PKG_VERSION"));
        let bridge = home.talk().await.basic_information();
        assert_eq!(bridge.vendor_id_read(0).await.unwrap(), 0xfff1);
        let bridge = home.talk().await.basic_information();
        assert_eq!(bridge.product_id_read(0).await.unwrap(), 0x8001);

        let parts = home.talk().await.descriptor();
        let parts = parts.parts_list_read_with(1, |parts| {
            let parts = parts.unwrap();
            parts.iter().map(|part| part.unwrap()).collect::<Vec<_>>()
        });
        assert_eq!(parts.await.unwrap(), [FIRST]);
        let kinds = home.talk().await.descriptor();
        let kinds = kinds.device_type_list_read_with(FIRST, |kinds| {
            let kinds = kinds.unwrap();
            let kinds = kinds.iter().map(|kind| kind.unwrap().device_type());
            kinds.map(Result::unwrap).collect::<Vec<_>>()
        });
        assert_eq!(kinds.await.unwrap(), [0x010c, 0x0013]);

        let info = home.talk().await.bridged_device_basic_information();
        let name = info.node_label_read_with(FIRST, |name| name.map(String::from));
        assert_eq!(name.await.unwrap().unwrap(), "Test Light 1");
        let info = home.talk().await.bridged_device_basic_information();
        let id = info.unique_id_read_with(FIRST, |id| id.map(String::from));
        assert_eq!(id.await.unwrap().unwrap(), "02:00:00:00:00:01");
        let dimming = home.talk().await.level_control();
        let features = dimming.feature_map_read(FIRST).await.unwrap();
        assert_eq!(features, 0b11, "dims a light and switches it on and off");
    });
}

#[test]
fn home_controls_a_light() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, _| {
        switch(home, FIRST, false).await;
        until(async || light.state() == state(0, 40, 200)).await;
        switch(home, FIRST, true).await;
        until(async || light.state() == state(1, 40, 200)).await;
        set_level(home, FIRST, 127).await;
        until(async || light.state() == state(1, 50, 200)).await;
        set_mireds(home, FIRST, 300).await;
        until(async || light.state() == state(1, 50, 300)).await;

        assert_eq!(light.take_writes().len(), 4, "one request per command");
        let identify = home.talk().await.identify();
        identify
            .identify(FIRST, |request| request.identify_time(5)?.end())
            .await
            .unwrap();
        until(async || light.blinks() == 1).await;
    });
}

#[test]
fn home_shows_what_happens_to_the_light_elsewhere() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, _| {
        let before = Shown {
            on: true,
            level: 102,
            mireds: 200,
        };
        until(async || shown(home, FIRST).await == before).await;
        light.take_writes();

        light.set(0, 80, 250);

        let after = Shown {
            on: false,
            level: 203,
            mireds: 250,
        };
        until(async || shown(home, FIRST).await == after).await;
        assert_eq!(light.take_writes(), [] as [serde_json::Value; 0]);
    });
}

#[test]
fn the_log_shows_switching_but_no_fades() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, bridge| {
        set_mireds(home, FIRST, 300).await;
        until(async || light.state() == state(1, 40, 300)).await;
        light.set(1, 80, 250);
        until(async || shown(home, FIRST).await.mireds == 250).await;
        switch(home, FIRST, false).await;
        until(async || bridge.log().contains(": set to off")).await;

        assert!(!bridge.log().contains("mireds"), "{}", bridge.log());
        assert!(!bridge.log().contains(": 80 %"), "{}", bridge.log());
    });
}

#[test]
fn the_log_shows_failed_switching_but_no_failed_fades_of_an_unreachable_light() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, bridge| {
        until(async || reachable(home, FIRST).await).await;
        light.plug_in(false);
        until(async || !reachable(home, FIRST).await).await;

        set_mireds(home, FIRST, 300).await;
        // Otherwise the bridge puts both changes into one request.
        until_tried(&light).await;
        try_to_switch_off(home, FIRST, &light, bridge).await;

        assert!(!bridge.log().contains("mireds"), "{}", bridge.log());
    });
}

/// Adaptive Lighting needs 370 mireds, but the lights end at 344. Home must keep its value,
/// or it would take the difference for a change made by hand and stop adapting.
#[test]
fn a_color_warmer_than_the_light_can_show_stays_in_home() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, bridge| {
        let color = home.talk().await.color_control();
        let warmest = color.color_temp_physical_max_mireds_read(FIRST).await;
        assert_eq!(warmest.unwrap(), 370);

        set_mireds(home, FIRST, 365).await;
        until(async || light.state() == state(1, 40, 344)).await;
        light.set(1, 41, 344);

        until(async || shown(home, FIRST).await.level == 104).await;
        assert_eq!(shown(home, FIRST).await.mireds, 365);

        // Makes the bridge start with 365. It saves the last color only after a few seconds.
        let settings = home.talk().await.color_control();
        let after_restart = Nullable::some(365);
        let written = settings.start_up_color_temperature_mireds_write(FIRST, after_restart);
        written.await.unwrap();
        light.plug_in(false);
        bridge.restart();
        home.reconnect();
        switch(home, FIRST, true).await;
        light.plug_in(true);
        until(async || reachable(home, FIRST).await).await;
        light.set(1, 42, 344);
        until(async || shown(home, FIRST).await.level == 107).await;
        assert_eq!(shown(home, FIRST).await.mireds, 365);
    });
}

/// Adaptive Lighting changes the color slowly while people use the button on the light.
#[test]
fn a_light_switched_off_by_hand_stays_off_while_its_color_fades() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, _| {
        until(async || reachable(home, FIRST).await).await;
        fade_to_mireds(home, FIRST, 300, 10).await;
        until(async || !light.take_writes().is_empty()).await;

        light.set(0, 40, 210);

        until(async || !shown(home, FIRST).await.on).await;
        assert_eq!(light.state()["on"], 0);
    });
}

#[test]
fn a_light_without_power_is_unreachable_and_returns_with_its_own_state() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, bridge| {
        until(async || reachable(home, FIRST).await).await;
        light.plug_in(false);
        until(async || !reachable(home, FIRST).await).await;
        try_to_switch_off(home, FIRST, &light, bridge).await;
        assert!(!shown(home, FIRST).await.on);

        light.plug_in(true);

        until(async || reachable(home, FIRST).await).await;
        until(async || shown(home, FIRST).await.on).await;
        assert_eq!(light.state(), state(1, 40, 200));
    });
}

#[test]
fn home_is_told_that_a_light_became_unreachable() {
    let light = FakeLight::new(1);
    pair(&mut Bridge::start(&[&light]), async |home, _| {
        until(async || reachable(home, FIRST).await).await;
        let version = home.version_of_info(FIRST).await;
        home.subscribe_to_reachable(FIRST).await;

        light.plug_in(false);

        home.next_report().await;
        assert!(!reachable(home, FIRST).await);
        assert_ne!(home.version_of_info(FIRST).await, version);
    });
}

#[test]
fn lights_keep_their_place_in_home_after_a_restart() {
    let (first, second) = (FakeLight::new(1), FakeLight::new(2));
    pair(
        &mut Bridge::start(&[&first, &second]),
        async |home, bridge| {
            set_level(home, SECOND, 254).await;
            until(async || second.state() == state(1, 100, 200)).await;
            let settings = home.talk().await.level_control();
            let when_switched_on = Nullable::some(127);
            let written = settings.on_level_write(SECOND, when_switched_on);
            written.await.unwrap();

            assert_eq!(bridge.storage_mode(), 0o700);
            first.plug_in(false);
            second.set(0, 60, 300);
            second.take_writes();
            bridge.announce(&[&second]);
            bridge.restart();
            home.reconnect();

            assert!(!reachable(home, FIRST).await);
            until(async || reachable(home, SECOND).await).await;
            let elsewhere = Shown {
                on: false,
                level: 152,
                mireds: 300,
            };
            until(async || shown(home, SECOND).await == elsewhere).await;
            let untouched: [serde_json::Value; 0] = [];
            assert_eq!(second.take_writes(), untouched, "the light owns its state");
            switch(home, SECOND, true).await;
            until(async || second.state() == state(1, 50, 300)).await;

            first.plug_in(true);
            until(async || reachable(home, FIRST).await).await;
            switch(home, FIRST, false).await;
            until(async || first.state() == state(0, 40, 200)).await;
        },
    );
}

#[test]
fn a_new_light_appears_and_a_moved_light_is_followed() {
    let (first, second) = (FakeLight::new(1), FakeLight::new(2));
    let other_device = FakeLight::new(3);
    other_device.plug_in(false);
    let mut bridge = Bridge::start(&[&other_device, &first]);
    pair(&mut bridge, async |home, bridge| {
        until(async || reachable(home, FIRST).await).await;
        let moved = first.moved();
        until(async || !reachable(home, FIRST).await).await;

        bridge.announce(&[&moved]);
        until(async || reachable(home, FIRST).await).await;

        bridge.announce(&[&moved, &second]);
        until(async || bridge.log().contains("starting again with the new light")).await;
        until(async || bridge.log().contains("Test Light 2: reachable")).await;
        home.reconnect();
        until(async || reachable(home, SECOND).await).await;
        let label = home.talk().await.bridged_device_basic_information();
        let label = label.node_label_read_with(SECOND, |label| label.map(String::from));
        assert_eq!(label.await.unwrap().unwrap(), "Test Light 2");
        switch(home, SECOND, false).await;
        until(async || second.state() == state(0, 40, 200)).await;
    });
}

#[test]
fn a_bridge_that_cannot_start_says_why() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_keylight-matter-bridge"))
        .env("KEYLIGHT_BRIDGE_PORT", "many")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    let log = String::from_utf8(output.stderr).unwrap();
    assert!(
        log.contains("KEYLIGHT_BRIDGE_PORT is not a valid number: many"),
        "{log}"
    );
}
