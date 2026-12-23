//! The lights the bridge has seen so far, kept in a file.
//!
//! Home recognizes a light by its endpoint number, so a light keeps its number for good,
//! also while it is switched off or has moved to another address.

use std::io::ErrorKind;
use std::net::SocketAddrV4;
use std::path::{Path, PathBuf};
use std::{fmt, fs};

use serde::{Deserialize, Serialize};

use super::{DiscoveryError, FoundLight};
use crate::light::LightId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownLight {
    #[serde(with = "id_as_text")]
    pub id: LightId,
    pub name: String,
    /// Empty once something else was found at the light's last address.
    pub address: Option<SocketAddrV4>,
    pub endpoint: u16,
}

/// What a scan told the bridge that it did not know yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sighting {
    Added(KnownLight),
    Moved(KnownLight),
}

impl fmt::Display for Sighting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (Self::Added(light) | Self::Moved(light)) = self;
        match (self, light.address) {
            (_, None) => write!(f, "{}: something else has its address now", light.name),
            (Self::Added(_), Some(address)) => write!(f, "{}: found at {address}", light.name),
            (Self::Moved(_), Some(address)) => write!(f, "{}: moved to {address}", light.name),
        }
    }
}

pub struct KnownLights {
    file: PathBuf,
    first_endpoint: u16,
    lights: Vec<KnownLight>,
}

impl KnownLights {
    /// The first light ever seen gets `first_endpoint`, the next ones count up from there.
    pub fn load(file: &Path, first_endpoint: u16) -> Result<Self, DiscoveryError> {
        let lights = match fs::read(file) {
            Ok(content) => serde_json::from_slice(&content)
                .map_err(|error| format!("cannot read {}: {error}", file.display()))?,
            Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(format!("cannot read {}: {error}", file.display()).into()),
        };
        Ok(Self {
            file: file.to_owned(),
            first_endpoint,
            lights,
        })
    }

    pub fn lights(&self) -> &[KnownLight] {
        &self.lights
    }

    /// Takes in what a scan found and saves it. `is_usable` decides whether a light that is
    /// new gets added: other Elgato devices announce themselves the same way.
    pub fn update(
        &mut self,
        found: Vec<FoundLight>,
        is_usable: impl Fn(&FoundLight) -> bool,
    ) -> Result<Vec<Sighting>, DiscoveryError> {
        let mut lights = self.lights.clone();
        let mut sightings = Vec::new();
        for light in found {
            sightings.extend(clear_address(&mut lights, &light));
            sightings.extend(take_in(&mut lights, self.first_endpoint, light, &is_usable));
        }
        if !sightings.is_empty() {
            self.save(&lights)?;
            self.lights = lights;
        }
        Ok(sightings)
    }

    /// Replaces the file in one step, so a crash never leaves half a file behind.
    fn save(&self, lights: &[KnownLight]) -> Result<(), DiscoveryError> {
        let next = self.file.with_extension("new");
        fs::write(&next, serde_json::to_vec_pretty(lights)?)
            .and_then(|()| fs::rename(&next, &self.file))
            .map_err(|error| format!("cannot write {}: {error}", self.file.display()).into())
    }
}

/// Forgets the address of a known light once another device is found there. Otherwise a
/// light that is switched off would be mistaken for the one that got its address.
fn clear_address(lights: &mut [KnownLight], found: &FoundLight) -> Option<Sighting> {
    let light = lights
        .iter_mut()
        .find(|known| known.address == Some(found.address) && known.id != found.id)?;
    light.address = None;
    Some(Sighting::Moved(light.clone()))
}

fn take_in(
    lights: &mut Vec<KnownLight>,
    first_endpoint: u16,
    found: FoundLight,
    is_usable: impl Fn(&FoundLight) -> bool,
) -> Option<Sighting> {
    if let Some(known) = lights.iter_mut().find(|known| known.id == found.id) {
        let moved = known.address != Some(found.address);
        known.address = Some(found.address);
        return moved.then(|| Sighting::Moved(known.clone()));
    }
    if !is_usable(&found) {
        return None;
    }
    let added = KnownLight {
        id: found.id,
        name: found.name,
        address: Some(found.address),
        endpoint: next_endpoint(lights).unwrap_or(first_endpoint),
    };
    lights.push(added.clone());
    Some(Sighting::Added(added))
}

fn next_endpoint(lights: &[KnownLight]) -> Option<u16> {
    lights.iter().map(|light| light.endpoint + 1).max()
}

mod id_as_text {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    use crate::light::LightId;

    pub fn serialize<S: Serializer>(id: &LightId, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(id)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<LightId, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::collections::{HashMap, HashSet};
    use tempfile::TempDir;

    fn found(number: u8, host: u8) -> FoundLight {
        FoundLight {
            id: format!("02:00:00:00:00:{number:02x}").parse().unwrap(),
            name: format!("Light {number}"),
            address: SocketAddrV4::new([192, 0, 2, host].into(), 9123),
        }
    }

    fn known(number: u8, host: u8, endpoint: u16) -> KnownLight {
        let FoundLight { id, name, address } = found(number, host);
        KnownLight {
            id,
            name,
            address: Some(address),
            endpoint,
        }
    }

    fn load(folder: &TempDir) -> KnownLights {
        KnownLights::load(&folder.path().join("lights.json"), 2).unwrap()
    }

    #[test]
    fn new_lights_are_numbered_and_remembered() {
        let folder = TempDir::new().unwrap();
        let mut lights = load(&folder);
        assert_eq!(lights.lights(), []);

        let sightings = lights
            .update(vec![found(1, 10), found(2, 11), found(1, 10)], |_| true)
            .unwrap();

        let expected = [known(1, 10, 2), known(2, 11, 3)];
        assert_eq!(sightings, expected.clone().map(Sighting::Added));
        assert_eq!(load(&folder).lights(), expected);
    }

    #[test]
    fn a_light_with_a_new_address_keeps_its_number() {
        let folder = TempDir::new().unwrap();
        let mut lights = load(&folder);
        lights
            .update(vec![found(1, 10), found(2, 11)], |_| true)
            .unwrap();

        let sightings = lights
            .update(vec![found(1, 20), found(2, 11)], |_| true)
            .unwrap();

        assert_eq!(sightings, [Sighting::Moved(known(1, 20, 2))]);
        assert_eq!(load(&folder).lights(), [known(1, 20, 2), known(2, 11, 3)]);
    }

    #[test]
    fn sightings_read_well_in_the_log() {
        let sightings = [Sighting::Added, Sighting::Moved]
            .map(|sighting| sighting(known(1, 10, 2)).to_string());
        assert_eq!(
            sightings,
            [
                "Light 1: found at 192.0.2.10:9123",
                "Light 1: moved to 192.0.2.10:9123"
            ]
        );
    }

    #[test]
    fn a_light_loses_its_address_to_whatever_is_found_there() {
        let folder = TempDir::new().unwrap();
        let mut lights = load(&folder);
        lights
            .update(vec![found(1, 10), found(2, 11)], |_| true)
            .unwrap();

        let sightings = lights
            .update(vec![found(2, 10), found(3, 10)], |light| {
                light.name != "Light 3"
            })
            .unwrap();

        let nowhere = |number, endpoint| KnownLight {
            address: None,
            ..known(number, 0, endpoint)
        };
        let expected = [nowhere(1, 2), known(2, 10, 3), nowhere(2, 3)];
        assert_eq!(sightings, expected.map(Sighting::Moved));
        assert_eq!(
            sightings[0].to_string(),
            "Light 1: something else has its address now"
        );
        assert_eq!(load(&folder).lights(), [nowhere(1, 2), nowhere(2, 3)]);
    }

    #[test]
    fn devices_the_bridge_cannot_use_are_not_added() {
        let folder = TempDir::new().unwrap();
        let mut lights = load(&folder);

        let sightings = lights
            .update(vec![found(1, 10), found(2, 11)], |light| {
                light.name == "Light 2"
            })
            .unwrap();

        assert_eq!(sightings, [Sighting::Added(known(2, 11, 2))]);
    }

    #[test]
    fn a_damaged_file_is_an_error_instead_of_a_fresh_start() {
        let folder = TempDir::new().unwrap();
        let file = folder.path().join("lights.json");
        fs::write(&file, r#"[{"id":"02:00"}]"#).unwrap();

        let error = KnownLights::load(&file, 2).err().unwrap().to_string();

        assert!(error.starts_with(&format!("cannot read {}: ", file.display())));
        assert!(error.contains("a light id is a MAC address"), "{error}");
    }

    #[test]
    fn a_file_that_cannot_be_read_or_written_is_an_error() {
        let folder = TempDir::new().unwrap();

        let unreadable = KnownLights::load(folder.path(), 2).err().unwrap();
        assert!(unreadable.to_string().starts_with("cannot read "));

        let mut lights = KnownLights::load(&folder.path().join("missing/lights.json"), 2).unwrap();
        let unwritable = lights.update(vec![found(1, 10)], |_| true).unwrap_err();
        assert!(unwritable.to_string().starts_with("cannot write "));
        assert_eq!(lights.lights(), [], "the next scan tries again");
    }

    proptest! {
        #[test]
        fn a_light_keeps_its_number_whatever_the_scans_find(
            found_lights in prop::collection::vec((0..6u8, 0..4u8), 1..30),
        ) {
            let mut lights = Vec::new();
            let mut numbers = HashMap::new();
            for (number, host) in found_lights {
                take_in(&mut lights, 2, found(number, host), |_| true);

                for light in &lights {
                    prop_assert_eq!(*numbers.entry(light.id).or_insert(light.endpoint), light.endpoint);
                }
                let distinct: HashSet<_> = numbers.values().collect();
                prop_assert_eq!(distinct.len(), lights.len());
            }
        }
    }
}
