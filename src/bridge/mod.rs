//! The Matter side: a bridge that Apple Home pairs with, with one device per light.

mod bridged_info;
mod hooks;
mod level;
mod light_devices;
mod pairing;

use std::error::Error;
use std::path::Path;

use futures_lite::future::{block_on, or};
use rs_matter::dm::clusters::basic_info::BasicInfoConfig;
use rs_matter::dm::clusters::desc::{ClusterHandler as _, DescHandler};
use rs_matter::dm::devices::DEV_TYPE_AGGREGATOR;
use rs_matter::dm::devices::test::{DAC_PRIVKEY, TEST_DEV_ATT, TEST_PID, TEST_VID};
use rs_matter::dm::networks::SysNetifs;
use rs_matter::dm::networks::eth::EthNetwork;
use rs_matter::dm::{Async, ChainedHandler, Dataver, Endpoint, Node};
use rs_matter::persist::DirKvBlobStore;
use rs_matter::stack::MatterStack;
use rs_matter::stack::eth::PreexistingEthernet;
use rs_matter::stack::net::std::StdNetStack;
use rs_matter::transport::network::mdns::builtin::BuiltinMdns;
use rs_matter::utils::init::InitMaybeUninit;
use rs_matter::{clusters, crypto::Crypto, crypto::default_crypto, devices, root_endpoint};

use crate::light::LightId;
use crate::sync::LightSync;
use light_devices::LightDevices;
use pairing::PairingSecret;

const BRIDGE: Endpoint<'static> = root_endpoint!(eth);
const LIST_OF_LIGHTS: Endpoint<'static> = Endpoint::new(
    1,
    devices!(DEV_TYPE_AGGREGATOR),
    clusters!(DescHandler::CLUSTER),
);

/// The first number that is free for a light.
pub const FIRST_LIGHT_ENDPOINT: u16 = LIST_OF_LIGHTS.id + 1;

/// Memory for the futures of the Matter stack. It panics at startup if this is too little.
const STACK_MEMORY: usize = 32 * 1024;

const DEVICE: BasicInfoConfig<'static> = BasicInfoConfig {
    vendor_name: "keylight-matter-bridge",
    product_name: "Key Light Bridge",
    // The ids that Matter reserves for tests. Only certified products have their own.
    vid: TEST_VID,
    pid: TEST_PID,
    sw_ver_str: env!("CARGO_PKG_VERSION"),
    ..BasicInfoConfig::new()
};

pub type BridgeError = Box<dyn Error + Send + Sync>;

/// A light as Home gets to see it.
pub struct BridgedLight {
    pub id: LightId,
    pub name: String,
    /// The number under which Home recognizes the light.
    pub endpoint: u16,
    pub sync: LightSync,
}

/// Serves Apple Home until `stop` completes, and returns why it stopped.
pub fn serve<Reason>(
    lights: &[BridgedLight],
    storage: &Path,
    port: u16,
    stop: impl Future<Output = Reason>,
) -> Result<Reason, BridgeError> {
    let secret = PairingSecret::load_or_create(&storage.join("pairing.json"))?;
    let stack: &'static MatterStack<STACK_MEMORY, EthNetwork> =
        Box::leak(Box::<MatterStack<STACK_MEMORY, EthNetwork>>::new_uninit()).init_with(
            MatterStack::init_with_port(&DEVICE, secret.for_matter(), &TEST_DEV_ATT, port),
        );
    let crypto = default_crypto(rand::rng(), DAC_PRIVKEY);
    let mut rand = crypto.rand()?;
    let mut store = DirKvBlobStore::new(storage.join("matter"));
    block_on(stack.startup(&crypto, &mut store))?;

    let mut endpoints = vec![BRIDGE, LIST_OF_LIGHTS];
    endpoints.extend(lights.iter().map(light_devices::endpoint_of));
    let node = Node {
        endpoints: &endpoints,
    };
    let light_devices = LightDevices {
        lights: lights
            .iter()
            .map(|light| {
                let handler = light_devices::handler_of(light, stack.matter(), rand);
                (light.endpoint, handler)
            })
            .collect(),
    };
    let handler = ChainedHandler::new(
        |endpoint, _| endpoint == BRIDGE.id,
        Async(MatterStack::<0, EthNetwork>::root_handler(
            stack.matter(),
            &(),
            rand,
        )),
        light_devices,
    )
    .chain(
        |endpoint, _| endpoint == LIST_OF_LIGHTS.id,
        Async(DescHandler::new_aggregator(Dataver::new_rand(&mut rand)).adapt()),
    );

    let network = PreexistingEthernet::new(StdNetStack::new(), SysNetifs, &(), BuiltinMdns::new());
    let matter = async {
        stack
            .run_eth(network, &crypto, (node, handler), stack.kv(store), ())
            .await?;
        Err("Matter stopped".into())
    };
    block_on(or(matter, async { Ok(stop.await) }))
}
