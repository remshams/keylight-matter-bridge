//! Finds the lights on the network and remembers them.

mod avahi;
mod known_lights;

use std::error::Error;
use std::net::SocketAddrV4;

use crate::light::LightId;
pub use avahi::browse;
pub use known_lights::{KnownLights, Sighting};

/// A light that announced itself on the network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundLight {
    pub id: LightId,
    pub name: String,
    pub address: SocketAddrV4,
}

pub type DiscoveryError = Box<dyn Error + Send + Sync>;
