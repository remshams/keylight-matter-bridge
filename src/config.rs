//! Settings from environment variables.

use std::env;
use std::path::PathBuf;
use std::str::FromStr;
use std::time::Duration;

/// Where pairing data and the known lights are kept.
const STORAGE: &str = "KEYLIGHT_BRIDGE_STORAGE";
/// The UDP port for Matter.
const PORT: &str = "KEYLIGHT_BRIDGE_PORT";
/// How often each light is asked for its state.
const READ_INTERVAL: &str = "KEYLIGHT_BRIDGE_READ_INTERVAL_MS";
/// How often the network is searched for lights.
const SCAN_INTERVAL: &str = "KEYLIGHT_BRIDGE_SCAN_INTERVAL_MS";

#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub storage: PathBuf,
    pub port: u16,
    pub read_interval: Duration,
    pub scan_interval: Duration,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from_variables(|name| env::var(name).ok())
    }

    fn from_variables(variable: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        Ok(Self {
            storage: variable(STORAGE).unwrap_or("storage".into()).into(),
            port: number(&variable, PORT, 5540)?,
            read_interval: Duration::from_millis(number(&variable, READ_INTERVAL, 3_000)?),
            scan_interval: Duration::from_millis(number(&variable, SCAN_INTERVAL, 30_000)?),
        })
    }
}

fn number<T: FromStr>(
    variable: impl Fn(&str) -> Option<String>,
    name: &str,
    default: T,
) -> Result<T, String> {
    match variable(name) {
        None => Ok(default),
        Some(text) => text
            .parse()
            .map_err(|_| format!("{name} is not a valid number: {text}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_a_default() {
        assert_eq!(
            Config::from_variables(|_| None),
            Ok(Config {
                storage: "storage".into(),
                port: 5540,
                read_interval: Duration::from_secs(3),
                scan_interval: Duration::from_secs(30),
            })
        );
    }

    #[test]
    fn variables_replace_the_defaults() {
        let config = Config::from_variables(|name| {
            let value = match name {
                "KEYLIGHT_BRIDGE_STORAGE" => "/data",
                "KEYLIGHT_BRIDGE_PORT" => "5541",
                "KEYLIGHT_BRIDGE_READ_INTERVAL_MS" => "100",
                "KEYLIGHT_BRIDGE_SCAN_INTERVAL_MS" => "200",
                _ => return None,
            };
            Some(value.into())
        });

        assert_eq!(
            config,
            Ok(Config {
                storage: "/data".into(),
                port: 5541,
                read_interval: Duration::from_millis(100),
                scan_interval: Duration::from_millis(200),
            })
        );
    }

    #[test]
    fn an_invalid_number_names_the_variable() {
        let config = Config::from_variables(|name| (name == PORT).then(|| "70000".into()));

        assert_eq!(
            config,
            Err("KEYLIGHT_BRIDGE_PORT is not a valid number: 70000".into())
        );
    }
}
