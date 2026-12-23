//! The language every feature shares: what a light is and what state it can be in.

use std::fmt;
use std::str::FromStr;

/// Whether a light is switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    On,
    Off,
}

/// A light's brightness in percent, from 1 to 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brightness(u8);

impl Brightness {
    pub const MIN: Self = Self(1);
    pub const MAX: Self = Self(100);

    pub fn clamped(percent: i64) -> Self {
        Self(percent.clamp(Self::MIN.0.into(), Self::MAX.0.into()) as u8)
    }

    pub const fn percent(self) -> u8 {
        self.0
    }
}

/// A color temperature the lights can show, from 143 to 344 mireds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorTemperature(u16);

impl ColorTemperature {
    pub const MIN: Self = Self(143);
    pub const MAX: Self = Self(344);

    pub fn clamped(mireds: i64) -> Self {
        Self(mireds.clamp(Self::MIN.0.into(), Self::MAX.0.into()) as u16)
    }

    pub const fn mireds(self) -> u16 {
        self.0
    }
}

/// Everything about a light that Home shows and controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightState {
    pub power: Power,
    pub brightness: Brightness,
    pub temperature: ColorTemperature,
}

/// The parts of a light's state that should change. The rest stays as the light has it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LightChange {
    pub power: Option<Power>,
    pub brightness: Option<Brightness>,
    pub temperature: Option<ColorTemperature>,
}

impl LightChange {
    /// Both changes in one. Where they disagree, the newer one counts.
    pub fn followed_by(self, newer: Self) -> Self {
        Self {
            power: newer.power.or(self.power),
            brightness: newer.brightness.or(self.brightness),
            temperature: newer.temperature.or(self.temperature),
        }
    }

    pub fn applied_to(self, state: LightState) -> LightState {
        LightState {
            power: self.power.unwrap_or(state.power),
            brightness: self.brightness.unwrap_or(state.brightness),
            temperature: self.temperature.unwrap_or(state.temperature),
        }
    }
}

impl From<Power> for LightChange {
    fn from(power: Power) -> Self {
        Self {
            power: Some(power),
            ..Self::default()
        }
    }
}

impl From<Brightness> for LightChange {
    fn from(brightness: Brightness) -> Self {
        Self {
            brightness: Some(brightness),
            ..Self::default()
        }
    }
}

impl From<ColorTemperature> for LightChange {
    fn from(temperature: ColorTemperature) -> Self {
        Self {
            temperature: Some(temperature),
            ..Self::default()
        }
    }
}

impl fmt::Display for LightChange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts = [
            self.power.map(|power| power.to_string()),
            self.brightness.map(|brightness| brightness.to_string()),
            self.temperature.map(|temperature| temperature.to_string()),
        ];
        f.write_str(&parts.into_iter().flatten().collect::<Vec<_>>().join(", "))
    }
}

impl fmt::Display for Power {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::On => "on",
            Self::Off => "off",
        })
    }
}

impl fmt::Display for Brightness {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} %", self.0)
    }
}

impl fmt::Display for ColorTemperature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} mireds", self.0)
    }
}

/// Identifies one light for good: its MAC address, which survives renames and new
/// IP addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LightId([u8; 6]);

#[derive(Debug, PartialEq, Eq)]
pub struct InvalidLightId;

impl fmt::Display for InvalidLightId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a light id is a MAC address such as 02:00:00:00:00:01")
    }
}

impl FromStr for LightId {
    type Err = InvalidLightId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let bytes = text
            .split(':')
            .map(|part| u8::from_str_radix(part, 16))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| InvalidLightId)?;
        bytes.try_into().map(Self).map_err(|_| InvalidLightId)
    }
}

impl fmt::Display for LightId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d, e, g] = self.0;
        write!(f, "{a:02x}:{b:02x}:{c:02x}:{d:02x}:{e:02x}:{g:02x}")
    }
}

/// Any state a light can be in, for property tests.
#[cfg(test)]
pub fn any_state() -> impl proptest::strategy::Strategy<Value = LightState> {
    use proptest::prelude::*;

    (any::<bool>(), 1..=100i64, 143..=344i64).prop_map(|(on, percent, mireds)| LightState {
        power: if on { Power::On } else { Power::Off },
        brightness: Brightness::clamped(percent),
        temperature: ColorTemperature::clamped(mireds),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_stays_within_1_and_100_percent() {
        let percents = [i64::MIN, 0, 1, 40, 100, 101].map(|p| Brightness::clamped(p).percent());
        assert_eq!(percents, [1, 1, 1, 40, 100, 100]);
    }

    #[test]
    fn color_temperature_stays_within_what_the_lights_can_show() {
        let mireds = [0, 142, 143, 200, 344, 370].map(|m| ColorTemperature::clamped(m).mireds());
        assert_eq!(mireds, [143, 143, 143, 200, 344, 344]);
    }

    #[test]
    fn a_change_reads_well_in_the_log() {
        let change = LightChange {
            power: Some(Power::On),
            brightness: Some(Brightness::clamped(40)),
            temperature: Some(ColorTemperature::clamped(200)),
        };
        assert_eq!(change.to_string(), "on, 40 %, 200 mireds");
        assert_eq!(LightChange::from(Power::Off).to_string(), "off");
    }

    #[test]
    fn a_newer_change_wins_and_keeps_what_it_leaves_open() {
        let change = |percent: Option<i64>, mireds: Option<i64>| LightChange {
            power: None,
            brightness: percent.map(Brightness::clamped),
            temperature: mireds.map(ColorTemperature::clamped),
        };
        assert_eq!(
            change(Some(40), Some(200)).followed_by(change(Some(50), None)),
            change(Some(50), Some(200))
        );
    }

    #[test]
    fn a_light_id_is_the_mac_address_in_any_case() {
        let id: LightId = "02:00:00:AB:cd:01".parse().unwrap();
        assert_eq!(id.to_string(), "02:00:00:ab:cd:01");
    }

    #[test]
    fn anything_but_a_mac_address_is_no_light_id() {
        for text in [
            "",
            "02:00:00:00:00",
            "02:00:00:00:00:01:02",
            "02:00:00:00:00:xy",
        ] {
            assert_eq!(text.parse::<LightId>(), Err(InvalidLightId), "{text}");
        }
        assert_eq!(
            InvalidLightId.to_string(),
            "a light id is a MAC address such as 02:00:00:00:00:01"
        );
    }
}
