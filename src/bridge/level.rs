//! Translates between the light's brightness and Matter's level.

use crate::light::Brightness;

pub const MIN_LEVEL: u8 = 1;
pub const MAX_LEVEL: u8 = 254;

/// The level for a brightness, rounded so that it translates back to the same brightness.
pub fn level_of(brightness: Brightness) -> u8 {
    rounded(brightness.percent(), MAX_LEVEL, Brightness::MAX.percent()) as u8
}

pub fn brightness_at(level: u8) -> Brightness {
    Brightness::clamped(rounded(level, Brightness::MAX.percent(), MAX_LEVEL).into())
}

fn rounded(value: u8, numerator: u8, denominator: u8) -> u16 {
    let denominator = u16::from(denominator);
    (u16::from(value) * u16::from(numerator) + denominator / 2) / denominator
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_brightness_survives_the_way_through_matter() {
        for percent in 1..=100 {
            let brightness = Brightness::clamped(percent);
            assert_eq!(brightness_at(level_of(brightness)), brightness);
        }
    }

    #[test]
    fn both_scales_share_their_ends_and_their_middle() {
        let levels = [1, 50, 100].map(|percent| level_of(Brightness::clamped(percent)));
        assert_eq!(levels, [3, 127, 254]);
        let percents = [MIN_LEVEL, 127, MAX_LEVEL].map(|level| brightness_at(level).percent());
        assert_eq!(percents, [1, 50, 100]);
    }
}
