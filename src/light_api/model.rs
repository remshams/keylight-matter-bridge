//! The JSON the lights speak, reduced to the fields the bridge uses.

use serde::{Deserialize, Serialize};

use super::LightError;
use crate::light::{Brightness, ColorTemperature, LightChange, LightState, Power};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    number_of_lights: i64,
    lights: [Change; 1],
}

/// The light keeps whatever a request leaves out.
#[derive(Serialize)]
struct Change {
    #[serde(skip_serializing_if = "Option::is_none")]
    on: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    brightness: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<u16>,
}

#[derive(Deserialize)]
struct Reply {
    lights: Vec<Light>,
}

#[derive(Deserialize)]
struct Light {
    on: i64,
    brightness: i64,
    temperature: i64,
}

impl From<LightChange> for Request {
    fn from(change: LightChange) -> Self {
        Self {
            number_of_lights: 1,
            lights: [Change {
                on: change.power.map(|power| (power == Power::On).into()),
                brightness: change.brightness.map(Brightness::percent),
                temperature: change.temperature.map(ColorTemperature::mireds),
            }],
        }
    }
}

pub fn parse(body: &str) -> Result<LightState, LightError> {
    let reply: Reply = serde_json::from_str(body)?;
    let light = reply.lights.first().ok_or("the reply lists no light")?;
    Ok(LightState {
        power: if light.on == 0 { Power::Off } else { Power::On },
        brightness: Brightness::clamped(light.brightness),
        temperature: ColorTemperature::clamped(light.temperature),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::any_state;
    use proptest::prelude::*;

    fn everything(state: LightState) -> LightChange {
        LightChange {
            power: Some(state.power),
            brightness: Some(state.brightness),
            temperature: Some(state.temperature),
        }
    }

    #[test]
    fn a_reply_without_a_light_is_an_error() {
        let error = parse(r#"{"numberOfLights":0,"lights":[]}"#).unwrap_err();
        assert_eq!(error.to_string(), "the reply lists no light");
    }

    #[test]
    fn fields_the_bridge_does_not_know_are_ignored() {
        let body = r#"{"lights":[{"on":1,"brightness":0,"temperature":900,"new":"x"}]}"#;
        assert_eq!(
            parse(body).unwrap(),
            LightState {
                power: Power::On,
                brightness: Brightness::clamped(1),
                temperature: ColorTemperature::clamped(344),
            }
        );
    }

    proptest! {
        #[test]
        fn what_the_bridge_writes_reads_back_the_same(state in any_state()) {
            let body = serde_json::to_string(&Request::from(everything(state))).unwrap();
            prop_assert_eq!(parse(&body).unwrap(), state);
        }

        #[test]
        fn a_damaged_reply_never_panics(state in any_state(), cut in 0..80usize, junk in ".{0,8}") {
            let mut body = serde_json::to_string(&Request::from(everything(state))).unwrap();
            body.truncate(cut);
            body.push_str(&junk);
            let _ = parse(&body);
        }
    }
}
