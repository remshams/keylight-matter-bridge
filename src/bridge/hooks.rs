//! Connects the Matter clusters of one light with its [`LightSync`].
//!
//! rs-matter keeps the values that Home shows. It calls the hooks when Home changes one,
//! and takes updates from them when the light changed on its own.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use log::debug;
use rs_matter::dm::Cluster;
use rs_matter::dm::clusters::app::color_control::{
    self, ColorCapabilitiesBitmap, ColorControlHooks, SetDeviceColor,
};
use rs_matter::dm::clusters::app::level_control::{self, LevelControlHooks};
use rs_matter::dm::clusters::app::on_off::{self, EffectVariantEnum, OnOffHooks};
use rs_matter::dm::clusters::decl::{
    color_control as color_cluster, level_control as level_cluster, on_off as on_off_cluster,
};
use rs_matter::dm::clusters::identify::{IdentifyAction, IdentifyHooks, IdentifyTypeEnum};
use rs_matter::{except, with};

use super::level::{MAX_LEVEL, MIN_LEVEL, brightness_at, level_of};
use crate::light::{Brightness, ColorTemperature, LightChange, LightState, Power};
use crate::sync::{Aspect, LightSync};

/// The range Home is told. Apple Home offers Adaptive Lighting only to lights that reach at
/// least 370 mireds. The lights end earlier, so they stay at their limit for the last bit.
const MIN_MIREDS: u16 = ColorTemperature::MIN.mireds();
const MAX_MIREDS: u16 = 370;

pub struct LightHooks {
    sync: LightSync,
    started: AtomicBool,
    /// The color temperature Home shows, as far as the light can follow it.
    shown_temperature: Mutex<Option<ColorTemperature>>,
    /// The brightness before rs-matter went to the lowest level, see `set_device_level`.
    before_lowest: Mutex<Option<Brightness>>,
}

impl LightHooks {
    pub fn new(sync: LightSync) -> Self {
        Self {
            sync,
            started: AtomicBool::new(false),
            shown_temperature: Mutex::default(),
            before_lowest: Mutex::new(None),
        }
    }

    /// Ends the start phase. While rs-matter starts, it sets every light to the state from
    /// before the restart. The light may have changed since then and keeps its own state,
    /// so those calls don't reach the light.
    pub fn start(&self) {
        self.started.store(true, Ordering::Relaxed);
    }

    pub fn sync(&self) -> &LightSync {
        &self.sync
    }

    fn change(&self, change: impl Into<LightChange>) {
        if self.started.load(Ordering::Relaxed) {
            let change = change.into();
            debug!("home asks for {change}");
            self.sync.change_from_home(change);
        }
    }

    /// Passes on the light's state whenever Home has to look at this aspect again.
    async fn follow(&self, aspect: Aspect, tell_home: impl Fn(LightState)) {
        loop {
            self.sync.changed(aspect).await;
            if let Some(state) = self.sync.home() {
                tell_home(state);
            }
        }
    }
}

impl OnOffHooks for LightHooks {
    const CLUSTER: Cluster<'static> =
        on_off_cluster::FULL_CLUSTER.with_features(on_off::Feature::LIGHTING.bits());

    fn set_on_off(&self, on: bool) {
        if on {
            self.change(Power::On);
            return;
        }
        self.change(Power::Off);
        if let Some(brightness) = self.before_lowest.lock().unwrap().take() {
            self.change(brightness);
            self.sync.show(Aspect::Brightness);
        }
    }

    /// The lights have no effects, they just switch off.
    async fn handle_off_with_effect(&self, _effect: EffectVariantEnum) {}

    async fn run<F: Fn(on_off::OutOfBandMessage)>(&self, notify: F) {
        self.follow(Aspect::Power, |state| {
            notify(on_off::OutOfBandMessage::Update(state.power == Power::On));
        })
        .await;
    }
}

impl LevelControlHooks for LightHooks {
    const MIN_LEVEL: u8 = MIN_LEVEL;
    const MAX_LEVEL: u8 = MAX_LEVEL;
    const FASTEST_RATE: u8 = 50;
    const CURRENT_LEVEL: Option<u8> = Some(MAX_LEVEL);
    const CLUSTER: Cluster<'static> = level_cluster::FULL_CLUSTER
        .with_features(
            level_control::Feature::LIGHTING
                .union(level_control::Feature::ON_OFF)
                .bits(),
        )
        .with_attrs(with!(
            required;
            level_cluster::AttributeId::RemainingTime
                | level_cluster::AttributeId::MinLevel
                | level_cluster::AttributeId::MaxLevel
                | level_cluster::AttributeId::StartUpCurrentLevel
        ))
        .with_cmds(except!(level_cluster::CommandId::MoveToClosestFrequency));

    /// Matter dims a light to the lowest level before it switches it off. The light should
    /// come back as bright as it was, so the brightness before that is remembered.
    fn set_device_level(&self, level: u8) -> Result<Option<u8>, ()> {
        *self.before_lowest.lock().unwrap() = if level == MIN_LEVEL {
            self.sync.home().map(|state| state.brightness)
        } else {
            None
        };
        self.change(brightness_at(level));
        Ok(Some(level))
    }

    async fn run<F: Fn(level_control::OutOfBandMessage)>(&self, notify: F) {
        self.follow(Aspect::Brightness, |state| {
            let level = level_of(state.brightness);
            notify(level_control::OutOfBandMessage::Update(level));
        })
        .await;
    }
}

impl ColorControlHooks for LightHooks {
    const CLUSTER: Cluster<'static> = color_cluster::FULL_CLUSTER
        .with_features(color_control::Feature::COLOR_TEMPERATURE.bits())
        .with_attrs(with!(
            required;
            color_cluster::AttributeId::ColorTemperatureMireds
                | color_cluster::AttributeId::ColorTempPhysicalMinMireds
                | color_cluster::AttributeId::ColorTempPhysicalMaxMireds
                | color_cluster::AttributeId::CoupleColorTempToLevelMinMireds
                | color_cluster::AttributeId::StartUpColorTemperatureMireds
                | color_cluster::AttributeId::RemainingTime
        ))
        .with_cmds(with!(
            color_cluster::CommandId::MoveToColorTemperature
                | color_cluster::CommandId::MoveColorTemperature
                | color_cluster::CommandId::StepColorTemperature
                | color_cluster::CommandId::StopMoveStep
        ));
    const COLOR_CAPABILITIES: ColorCapabilitiesBitmap = ColorCapabilitiesBitmap::COLOR_TEMPERATURE;
    const COLOR_TEMP_PHYSICAL_MIN_MIREDS: u16 = MIN_MIREDS;
    const COLOR_TEMP_PHYSICAL_MAX_MIREDS: u16 = MAX_MIREDS;
    const COUPLE_COLOR_TEMP_TO_LEVEL_MIN_MIREDS: u16 = MIN_MIREDS;

    fn set_device_color(&self, color: SetDeviceColor) -> Result<(), ()> {
        let SetDeviceColor::ColorTemperature { mireds } = color else {
            return Err(());
        };
        let temperature = ColorTemperature::clamped(mireds.into());
        *self.shown_temperature.lock().unwrap() = Some(temperature);
        self.change(temperature);
        Ok(())
    }

    /// Home keeps a value that the light agrees with, because it can be more exact: 365
    /// mireds in Home are 344 at the light. Home would take the 344 for a change made by
    /// hand and end Adaptive Lighting.
    async fn run<F: Fn(color_control::OutOfBandMessage)>(&self, notify: F) {
        self.follow(Aspect::Temperature, |state| {
            let shown = self
                .shown_temperature
                .lock()
                .unwrap()
                .replace(state.temperature);
            if shown == Some(state.temperature) {
                return;
            }
            let mireds = state.temperature.mireds();
            notify(color_control::OutOfBandMessage::Update(
                SetDeviceColor::ColorTemperature { mireds },
            ));
        })
        .await;
    }
}

impl IdentifyHooks for LightHooks {
    fn identify_type(&self) -> IdentifyTypeEnum {
        IdentifyTypeEnum::LightOutput
    }

    /// The light blinks a few times and stops on its own.
    fn identify(&self, action: IdentifyAction) {
        if let IdentifyAction::Time(_) = action {
            self.sync.identify();
        }
    }
}
