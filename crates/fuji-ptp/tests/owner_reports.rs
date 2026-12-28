use fujimod_fuji_ptp::{
    recipe::{Setting, Value},
    settings::{Capabilities, Identity},
};
fn caps(model: &str, firmware: &str) -> Capabilities {
    Capabilities::documented(Identity {
        model: model.into(),
        firmware: firmware.into(),
        serial: "synthetic".into(),
    })
    .unwrap()
}
fn raw(caps: &Capabilities, setting: Setting, value: Value) -> &[u8] {
    &caps.properties[&setting].values[&value]
}
#[test]
fn owner_profiles_are_exact_firmware_bank_only_and_require_qualification() {
    for (model, firmware, slots) in [("GFX100S", "2.13", 6), ("X-M5", "1.30", 4)] {
        let c = caps(model, firmware);
        assert_eq!(c.slots, slots);
        assert_eq!(c.selector, Some(0xd18c));
        assert!(c.qualification.is_empty());
        assert!(c.properties.values().all(|p| p.live_code.is_none()));
        assert!(c.write_order.iter().all(|s| c.properties.contains_key(s)));
        for setting in [
            Setting::FilmSimulation,
            Setting::WhiteBalance,
            Setting::DynamicRange,
            Setting::DynamicRangePriority,
            Setting::Clarity,
        ] {
            assert!(!c.write_order.contains(&setting));
        }
        assert_eq!(
            raw(&c, Setting::DynamicRange, Value::Choice("AUTO".into())),
            [255, 255]
        );
        assert!(
            Capabilities::documented(Identity {
                model: model.into(),
                firmware: "unknown".into(),
                serial: String::new()
            })
            .is_err()
        );
    }
}
#[test]
fn gfx_does_not_inherit_aps_c_sizes_or_unobserved_ranges() {
    let c = caps("GFX100S", "2.13");
    assert_eq!(c.properties[&Setting::ImageSize].values.len(), 1);
    assert_eq!(
        raw(&c, Setting::ImageSize, Value::Choice("L 4:3".into())),
        [14, 0]
    );
    assert_eq!(
        raw(&c, Setting::MonochromeWarmCool, Value::Integer(2)),
        [20, 0]
    );
    assert_eq!(
        raw(&c, Setting::MonochromeMagentaGreen, Value::Integer(-1)),
        [246, 255]
    );
    assert!(
        !c.properties[&Setting::MonochromeWarmCool]
            .values
            .contains_key(&Value::Integer(18))
    );
    assert!(c.properties[&Setting::Kelvin].values.is_empty());
    assert!(
        !c.properties[&Setting::FilmSimulation]
            .values
            .contains_key(&Value::Choice("REALA ACE".into()))
    );
}
#[test]
fn xm5_retains_exact_confirmed_values_and_excludes_refused_auto_priority() {
    let c = caps("X-M5", "1.30");
    assert_eq!(
        raw(
            &c,
            Setting::FilmSimulation,
            Value::Choice("REALA ACE".into())
        ),
        [20, 0]
    );
    assert_eq!(
        raw(&c, Setting::Highlight, Value::HalfSteps(-1)),
        [251, 255]
    );
    assert_eq!(
        raw(&c, Setting::Kelvin, Value::Integer(5300)),
        5300u16.to_le_bytes()
    );
    assert_eq!(c.properties[&Setting::DynamicRangePriority].values.len(), 1);
    assert!(c.properties[&Setting::Shadow].values.is_empty());
    assert!(c.properties[&Setting::MonochromeWarmCool].values.is_empty());
    for raw in c.properties[&Setting::Grain].values.values() {
        assert!((1..=5).contains(&raw[0]));
        assert_eq!(raw.len(), 2);
    }
}
#[test]
fn x100v_retains_whole_step_tones_and_live_write_tested_settings_only() {
    let c = caps("X100V", "3.01");
    assert_eq!(c.slots, 7);
    assert_eq!(c.selector, Some(0xd18c));
    assert!(c.qualification.is_empty());
    assert!(c.properties.values().all(|p| p.live_code.is_none()));
    assert!(c.write_order.iter().all(|s| c.properties.contains_key(s)));
    // This crate's own write+readback test covered exactly these ten settings.
    for setting in [
        Setting::FilmSimulation,
        Setting::DynamicRange,
        Setting::DynamicRangePriority,
        Setting::WhiteBalance,
        Setting::Highlight,
        Setting::Shadow,
        Setting::Color,
        Setting::Sharpness,
        Setting::NoiseReduction,
        Setting::Clarity,
    ] {
        assert!(c.write_order.contains(&setting));
    }
    // Read-confirmed on real hardware, but never write-tested here.
    for setting in [
        Setting::Kelvin,
        Setting::WhiteBalanceRed,
        Setting::WhiteBalanceBlue,
        Setting::Grain,
        Setting::ColorChrome,
        Setting::ColorChromeBlue,
        Setting::MonochromeWarmCool,
        Setting::MonochromeMagentaGreen,
    ] {
        assert!(!c.write_order.contains(&setting));
    }
    // Live-verified 2026-12-28: raw half-step values (odd HalfSteps units,
    // e.g. 1 => +0.5) were rejected with PTP 0x201C; only whole steps
    // (even HalfSteps units) were ever accepted on this body.
    assert!(
        !c.properties[&Setting::Highlight]
            .values
            .contains_key(&Value::HalfSteps(1))
    );
    assert!(
        !c.properties[&Setting::Highlight]
            .values
            .contains_key(&Value::HalfSteps(3))
    );
    assert_eq!(raw(&c, Setting::Highlight, Value::HalfSteps(2)), [10, 0]);
    assert_eq!(
        raw(&c, Setting::Highlight, Value::HalfSteps(-2)),
        [246, 255]
    );
    assert_eq!(raw(&c, Setting::Shadow, Value::HalfSteps(4)), [20, 0]);
    // Only the 3 film simulations this body was read/written at are kept; the
    // 3 XP5-only codes (this body's own firmware has no tokens for them at
    // all -- a separate static-analysis finding) are correctly absent.
    assert_eq!(c.properties[&Setting::FilmSimulation].values.len(), 3);
    assert!(
        !c.properties[&Setting::FilmSimulation]
            .values
            .contains_key(&Value::Choice("REALA ACE".into()))
    );
    // Smooth Skin answered GetDevicePropValue on real hardware despite being
    // absent from this body's own GetDeviceInfo property list -- unresolved,
    // so no value is claimed for it.
    assert!(c.properties[&Setting::SmoothSkin].values.is_empty());
    assert!(
        Capabilities::documented(Identity {
            model: "X100V".into(),
            firmware: "unknown".into(),
            serial: String::new()
        })
        .is_err()
    );
}
