//! keylight-matter-bridge: a Matter bridge that exposes Elgato Key Lights to Apple Home.
//!
//! See `docs/architecture/architecture.md` for how the modules work together.

mod bridge;
mod config;
mod discovery;
mod light;
mod light_api;
mod sync;

// Provides the clock for the timers of rs-matter.
use embassy_time as _;

use std::collections::HashMap;
use std::error::Error;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, ExitCode};
use std::thread;
use std::time::Duration;

use async_signal::{Signal, Signals};
use futures_lite::StreamExt;
use futures_lite::future::or;
use log::{error, info, warn};

use bridge::BridgedLight;
use config::Config;
use discovery::{FoundLight, KnownLights, Sighting};
use light::{LightChange, LightId, LightState};
use light_api::{LightClient, LightError};
use sync::{Connection, LightSync};

type AnyError = Box<dyn Error + Send + Sync>;

/// rs-matter logs a lot. `rs_matter_node` prints the pairing code.
const LOG: &str = "info,rs_matter=warn,rs_matter_node=info";

fn main() -> ExitCode {
    env_logger::init_from_env(env_logger::Env::default().default_filter_or(LOG));
    let error = match run() {
        Ok(Stop::Terminated) => return ExitCode::SUCCESS,
        Ok(Stop::LightAdded) => start_again().into(),
        Err(error) => error,
    };
    error!("{error}");
    ExitCode::FAILURE
}

/// Why the bridge stops.
enum Stop {
    /// Matter fixes the list of lights when it starts, so the program has to start again.
    LightAdded,
    Terminated,
}

fn run() -> Result<Stop, AnyError> {
    let config = Config::from_env()?;
    create_storage(&config.storage)?;
    bridge_known_lights(&config)
}

/// Replaces this process with a new one. It only returns if that did not work.
fn start_again() -> io::Error {
    info!("starting again with the new light");
    Command::new("/proc/self/exe").exec()
}

/// The keys that Home trusts are kept here, so only the owner gets access.
fn create_storage(folder: &Path) -> Result<(), AnyError> {
    fs::create_dir_all(folder)
        .and_then(|()| fs::set_permissions(folder, Permissions::from_mode(0o700)))
        .map_err(|error| format!("cannot use {}: {error}", folder.display()).into())
}

fn bridge_known_lights(config: &Config) -> Result<Stop, AnyError> {
    let mut known = KnownLights::load(
        &config.storage.join("lights.json"),
        bridge::FIRST_LIGHT_ENDPOINT,
    )?;
    scan(&mut known);

    let lights: Vec<BridgedLight> = known
        .lights()
        .iter()
        .map(|light| BridgedLight {
            id: light.id,
            name: light.name.clone(),
            endpoint: light.endpoint,
            sync: LightSync::new(&light.name, config.read_interval),
        })
        .collect();
    let clients: HashMap<LightId, LightClient> = known
        .lights()
        .iter()
        .map(|light| (light.id, LightClient::new(light.address)))
        .collect();
    for light in &lights {
        let (sync, client) = (light.sync.clone(), clients[&light.id].clone());
        thread::spawn(move || sync.run(&client));
    }

    let (light_added, added) = async_channel::bounded(1);
    let scan_interval = config.scan_interval;
    thread::spawn(move || {
        follow_moves(&mut known, &clients, scan_interval);
        let _ = light_added.send_blocking(());
    });
    let mut signals = Signals::new([Signal::Term, Signal::Int])?;
    let stop = or(
        async {
            let _ = added.recv().await;
            Stop::LightAdded
        },
        async {
            signals.next().await;
            Stop::Terminated
        },
    );
    bridge::serve(&lights, &config.storage, config.port, stop)
}

/// Follows lights to their new addresses, until a new light turns up.
fn follow_moves(
    known: &mut KnownLights,
    clients: &HashMap<LightId, LightClient>,
    interval: Duration,
) {
    loop {
        #[expect(clippy::disallowed_methods, reason = "the pause between two scans")]
        thread::sleep(interval);
        for sighting in scan(known) {
            match sighting {
                Sighting::Moved(light) => clients[&light.id].move_to(light.address),
                Sighting::Added(_) => return,
            }
        }
    }
}

fn scan(known: &mut KnownLights) -> Vec<Sighting> {
    let sightings = discovery::browse()
        .and_then(|found| known.update(found, answers_like_a_light))
        .unwrap_or_else(|error| {
            warn!("{error}");
            Vec::new()
        });
    for sighting in &sightings {
        info!("{sighting}");
    }
    sightings
}

/// Other Elgato devices announce themselves the same way, but don't have these settings.
fn answers_like_a_light(found: &FoundLight) -> bool {
    LightClient::new(Some(found.address)).read().is_ok()
}

impl Connection for LightClient {
    type Error = LightError;

    fn read(&self) -> Result<LightState, LightError> {
        self.read()
    }

    fn write(&self, change: LightChange) -> Result<(), LightError> {
        self.write(change)
    }

    fn identify(&self) -> Result<(), LightError> {
        self.identify()
    }
}
