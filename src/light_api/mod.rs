//! The HTTP API of a Key Light on the local network.

mod model;

use std::error::Error;
use std::net::SocketAddrV4;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ureq::Agent;

use crate::light::{LightChange, LightState};
use model::Request;

/// Lights answer within 40 ms, so one that needs this long is off or out of reach.
const TIMEOUT: Duration = Duration::from_secs(2);

pub type LightError = Box<dyn Error + Send + Sync>;

/// Talks to one light. Clones share the address, so a light that moved to a new
/// address is followed everywhere at once.
#[derive(Clone)]
pub struct LightClient {
    agent: Agent,
    /// Empty while it isn't known where the light is.
    address: Arc<Mutex<Option<SocketAddrV4>>>,
}

impl LightClient {
    pub fn new(address: Option<SocketAddrV4>) -> Self {
        let agent = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .proxy(None)
            .build()
            .into();
        Self {
            agent,
            address: Arc::new(Mutex::new(address)),
        }
    }

    pub fn move_to(&self, address: Option<SocketAddrV4>) {
        *self.address.lock().unwrap() = address;
    }

    pub fn read(&self) -> Result<LightState, LightError> {
        let mut reply = self.agent.get(self.url("lights")?).call()?;
        let body = reply.body_mut().read_to_string()?;
        model::parse(&body)
    }

    pub fn write(&self, change: LightChange) -> Result<(), LightError> {
        let body = serde_json::to_string(&Request::from(change))?;
        self.agent
            .put(self.url("lights")?)
            .content_type("application/json")
            .send(body)?;
        Ok(())
    }

    /// Makes the light blink, so its owner can tell which one it is.
    pub fn identify(&self) -> Result<(), LightError> {
        self.agent.post(self.url("identify")?).send_empty()?;
        Ok(())
    }

    fn url(&self, resource: &str) -> Result<String, LightError> {
        let address = self.address.lock().unwrap();
        let address = address.ok_or("its address is not known")?;
        Ok(format!("http://{address}/elgato/{resource}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::light::{Brightness, ColorTemperature, Power};
    use httpmock::prelude::*;
    use serde_json::json;
    use std::net::SocketAddr;

    fn address_of(server: &MockServer) -> Option<SocketAddrV4> {
        match *server.address() {
            SocketAddr::V4(address) => Some(address),
            SocketAddr::V6(_) => panic!("the mock server listens on IPv4"),
        }
    }

    fn state() -> LightState {
        LightState {
            power: Power::Off,
            brightness: Brightness::clamped(40),
            temperature: ColorTemperature::clamped(200),
        }
    }

    #[test]
    fn reads_the_state_of_the_light() {
        let server = MockServer::start();
        server.mock(|when, then| {
            when.method(GET).path("/elgato/lights");
            then.status(200).json_body(json!({
                "numberOfLights": 1,
                "lights": [{"on": 0, "brightness": 40, "temperature": 200}]
            }));
        });

        let client = LightClient::new(address_of(&server));

        assert_eq!(client.read().unwrap(), state());
    }

    #[test]
    fn writes_only_what_changes() {
        let server = MockServer::start();
        let written = server.mock(|when, then| {
            when.method(PUT)
                .path("/elgato/lights")
                .header("content-type", "application/json")
                .json_body(json!({
                    "numberOfLights": 1,
                    "lights": [{"brightness": 40}]
                }));
            then.status(200);
        });
        let change = Brightness::clamped(40).into();

        LightClient::new(address_of(&server)).write(change).unwrap();

        written.assert();
    }

    #[test]
    fn asks_the_light_to_blink() {
        let server = MockServer::start();
        let blinked = server.mock(|when, then| {
            when.method(POST).path("/elgato/identify");
            then.status(200);
        });

        LightClient::new(address_of(&server)).identify().unwrap();

        blinked.assert();
    }

    #[test]
    fn an_error_status_is_a_failure() {
        let server = MockServer::start();
        server.mock(|_, then| {
            then.status(500);
        });
        let client = LightClient::new(address_of(&server));

        assert!(client.read().is_err());
        assert!(client.write(LightChange::default()).is_err());
        assert!(client.identify().is_err());
    }

    #[test]
    fn all_clones_follow_a_light_to_its_new_address() {
        let server = MockServer::start();
        let blinked = server.mock(|when, then| {
            when.method(POST).path("/elgato/identify");
            then.status(200);
        });
        let client = LightClient::new(None);
        let clone = client.clone();
        let error = clone.identify().unwrap_err();
        assert_eq!(error.to_string(), "its address is not known");

        client.move_to(address_of(&server));

        clone.identify().unwrap();
        blinked.assert();
    }
}
