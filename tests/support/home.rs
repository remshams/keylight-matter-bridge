//! Stands in for Apple Home: pairs with the bridge and controls the lights through Matter.

use std::net::{Ipv6Addr, SocketAddrV6, UdpSocket};
use std::num::NonZeroU8;
use std::time::Duration;

use async_io::{Async, Timer};
use futures_lite::future::{block_on, or, zip};
use rand::Rng;
use rs_matter::Matter;
use rs_matter::cert::r#gen::VALID_FOREVER;
use rs_matter::cert::{MAX_CERT_TLV_AND_ASN1_LEN, MAX_CERT_TLV_LEN};
use rs_matter::crypto::{
    CanonAeadKey, CanonPkcSecretKey, Crypto, SecretKey, SigningSecretKey, test_only_crypto,
};
use rs_matter::dm::clusters::decl::bridged_device_basic_information::{self, AttributeId};
use rs_matter::dm::devices::test::{TEST_DEV_ATT, TEST_DEV_COMM, TEST_DEV_DET};
use rs_matter::error::Error;
use rs_matter::im::{AttrPath, AttrResp, GenericPath, ImClient, SubscribeOutcome};
use rs_matter::onboard::cac::{IcacGenerator, RcacGenerator};
use rs_matter::onboard::noc::NocGenerator;
use rs_matter::onboard::{CommissionOptions, Commissioner};
use rs_matter::sc::ExchangeInitiator as _;
use rs_matter::transport::exchange::Exchange;
use rs_matter::transport::network::mdns::{DottedName, MdnsRemoteService};
use rs_matter::transport::network::{Address, IpAddr, MatterRemoteService, NoNetwork, SocketAddr};
use rs_matter::transport::session::SessionMode;
use rs_matter::utils::storage::String as MatterString;

use super::bridge::Bridge;

const FABRIC: u64 = 1;
const HOME_NODE: u64 = 1000;
const BRIDGE_NODE: u64 = 1001;
const VENDOR: u16 = 0xfff1;
/// How long a test may take before something counts as broken.
const PATIENCE: Duration = Duration::from_secs(10);

pub struct Home {
    matter: &'static Matter<'static>,
    fabric: NonZeroU8,
}

/// Pairs with the bridge and then runs the test.
pub fn pair(bridge: &mut Bridge, test: impl AsyncFnOnce(&Home, &mut Bridge)) {
    let matter: &Matter = Box::leak(Box::new(Matter::new(
        &TEST_DEV_DET,
        TEST_DEV_COMM,
        &TEST_DEV_ATT,
        0,
    )));
    let address = SocketAddrV6::new(Ipv6Addr::LOCALHOST, bridge.port, 0, 0);
    let socket = Async::<UdpSocket>::bind((Ipv6Addr::UNSPECIFIED, 0)).unwrap();
    let crypto = test_only_crypto();
    let network = async {
        zip(
            matter.run(&crypto, &socket, &socket, NoNetwork),
            answer_lookups(matter, address),
        )
        .await
        .0
        .unwrap();
    };
    let test = async {
        let passcode = eventually(|| async { bridge.passcode() }).await;
        let fabric = commission(matter, address, passcode).await.unwrap();
        test(&Home { matter, fabric }, bridge).await;
    };
    let too_late = async {
        #[expect(clippy::disallowed_methods, reason = "the deadline of the whole test")]
        Timer::after(PATIENCE).await;
        panic!("the bridge did not do what the test waits for");
    };
    block_on(or(test, or(network, too_late)));
}

/// Repeats an attempt until it succeeds.
pub async fn eventually<T>(mut attempt: impl AsyncFnMut() -> Option<T>) -> T {
    loop {
        if let Some(result) = attempt().await {
            return result;
        }
        #[expect(clippy::disallowed_methods, reason = "the pause between two attempts")]
        Timer::after(Duration::from_millis(20)).await;
    }
}

impl Home {
    /// Opens a conversation for one request.
    pub async fn talk(&self) -> Exchange<'static> {
        Exchange::initiate(self.matter, test_only_crypto(), self.fabric, BRIDGE_NODE)
            .await
            .unwrap()
    }

    /// The version of what the bridge says about a light. It changes with every news, and
    /// Home uses it to skip what it already knows.
    pub async fn version_of_info(&self, light: u16) -> u32 {
        let paths = [reachable_of(light)];
        let request = self.talk().await.read_with(|request| {
            request
                .attr_requests_from(&paths)?
                .fabric_filtered(false)?
                .end()
        });
        let answer = request.await.unwrap();
        let answer = answer.response().unwrap();
        let first = answer.attr_reports.unwrap().iter().next().unwrap();
        let AttrResp::Data(data) = first.unwrap() else {
            panic!("the bridge has no info about the light");
        };
        data.data_ver.unwrap()
    }

    /// Asks the bridge to report by itself when a light becomes reachable or unreachable.
    pub async fn subscribe_to_reachable(&self, light: u16) {
        let paths = [reachable_of(light)];
        let request = self.talk().await.subscribe_with(|request| {
            request
                .keep_subs(true)?
                .min_int_floor(0)?
                .max_int_ceil(60)?
                .attr_requests_from(&paths)?
                .fabric_filtered(false)?
                .end()
        });
        let mut chunk = request.await.unwrap();
        while let SubscribeOutcome::NextChunk(next) = chunk.complete().await.unwrap() {
            chunk = next;
        }
    }

    /// Waits until the bridge reports something without being asked.
    pub async fn next_report(&self) {
        let mut exchange = Exchange::accept(self.matter.transport()).await.unwrap();
        exchange.recv_fetch().await.unwrap();
        exchange.acknowledge().await.unwrap();
    }

    /// After a restart the bridge no longer knows the session, so Home opens a new one.
    pub fn reconnect(&self) {
        self.matter.with_state(|state| {
            state.sessions.remove_where(|session| {
                matches!(session.get_session_mode(), SessionMode::Case { .. })
            });
        });
    }
}

fn reachable_of(light: u16) -> AttrPath {
    AttrPath::from_gp(&GenericPath::new(
        Some(light),
        Some(bridged_device_basic_information::FULL_CLUSTER.id),
        Some(AttributeId::Reachable as _),
    ))
}

async fn commission(
    matter: &Matter<'_>,
    bridge: SocketAddrV6,
    passcode: u32,
) -> Result<NonZeroU8, Error> {
    let crypto = &test_only_crypto();
    let mut root_buffer = [0; MAX_CERT_TLV_AND_ASN1_LEN];
    let mut root = RcacGenerator::new(&mut root_buffer);
    let (root_key, root) = root.generate(crypto, FABRIC, VALID_FOREVER)?;
    let mut authority_buffer = [0; MAX_CERT_TLV_AND_ASN1_LEN];
    let mut authority = IcacGenerator::new(&mut authority_buffer);
    let (authority_key, authority) =
        authority.generate(crypto, root_key.reference(), root, VALID_FOREVER)?;
    let mut node_buffer = [0; MAX_CERT_TLV_AND_ASN1_LEN];
    let mut nodes =
        NocGenerator::create(authority_key.reference(), root, authority, &mut node_buffer)?;

    let key = crypto.generate_secret_key()?;
    let mut request_buffer = [0; 256];
    let request = key.csr(&mut request_buffer)?;
    let mut key_bytes = CanonPkcSecretKey::new();
    key.write_canon(&mut key_bytes)?;
    let own = nodes.generate(crypto, request, HOME_NODE, &[], VALID_FOREVER)?;
    let mut group_key = CanonAeadKey::new();
    crypto.rand()?.fill_bytes(group_key.access_mut());
    let fabric = matter.with_state(|state| {
        let added = state.fabrics.add(
            crypto,
            key_bytes.reference(),
            root,
            own,
            authority,
            Some(group_key.reference()),
            VENDOR,
            HOME_NODE,
        );
        added.map(|fabric| fabric.fab_idx())
    })?;

    let mut buffer = [0; MAX_CERT_TLV_LEN];
    let mut commissioner = Commissioner::new(matter, crypto, fabric, &mut nodes, &mut buffer);
    let options = CommissionOptions {
        allow_test_attestation: true,
        ..CommissionOptions::default()
    };
    let address = Address::Udp(SocketAddr::V6(bridge));
    let paired = commissioner
        .commission(address, passcode, &options, BRIDGE_NODE, VALID_FOREVER, &())
        .await?;
    commissioner.complete_via_case(&paired, &()).await?;
    Ok(fabric)
}

/// Tells Home where the bridge is, so that the tests need no mDNS on a real network.
async fn answer_lookups(matter: &Matter<'_>, bridge: SocketAddrV6) {
    let responder = matter.transport().mdns_responder();
    loop {
        let service = responder.wait_resolve_request().await;
        if !matches!(service, MatterRemoteService::Operational { .. }) {
            continue;
        }
        let mut name = MatterString::<128>::new();
        service.instance_name(&mut name);
        matter.transport().try_deposit_mdns_resolve(
            &MdnsRemoteService {
                instance_name: DottedName(name.as_str()),
                port: Some(bridge.port()),
                addrs: std::iter::once(IpAddr::V6(*bridge.ip())),
                txt: std::iter::empty(),
                scope_id: 0,
            },
            &[],
        );
    }
}
