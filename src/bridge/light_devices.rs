//! The Matter devices behind the bridge, one endpoint per light.

use rand::Rng;
use rs_matter::dm::clusters::app::color_control::{self, ColorControlHandler, ColorControlHooks};
use rs_matter::dm::clusters::app::level_control::{self, LevelControlHandler, LevelControlHooks};
use rs_matter::dm::clusters::app::on_off::{self, OnOffHandler, OnOffHooks};
use rs_matter::dm::clusters::decl::bridged_device_basic_information::ClusterHandler as _;
use rs_matter::dm::clusters::desc::{ClusterHandler as _, DescHandler};
use rs_matter::dm::clusters::groups::{ClusterHandler as _, GroupsHandler};
use rs_matter::dm::clusters::identify::{self, IdentifyHandler};
use rs_matter::dm::devices::{DEV_TYPE_BRIDGED_NODE, DEV_TYPE_COLOR_TEMPERATURE_LIGHT};
use rs_matter::dm::{
    Async, AsyncHandler, Dataver, EmptyHandler, Endpoint, HandlerContext, InvokeContext,
    InvokeReply, LifecycleOp, MatchContext, ReadContext, ReadReply, WriteContext,
};
use rs_matter::error::{Error, ErrorCode};
use rs_matter::persist::VENDOR_KEYS_START;
use rs_matter::utils::futures::select_slice;
use rs_matter::{Matter, clusters, devices};

use super::BridgedLight;
use super::bridged_info::BridgedInfo;
use super::hooks::LightHooks;

pub fn endpoint_of(light: &BridgedLight) -> Endpoint<'static> {
    Endpoint::new(
        light.endpoint,
        devices!(DEV_TYPE_COLOR_TEMPERATURE_LIGHT, DEV_TYPE_BRIDGED_NODE),
        clusters!(
            DescHandler::CLUSTER,
            identify::CLUSTER,
            GroupsHandler::CLUSTER,
            BridgedInfo::CLUSTER,
            <LightHooks as OnOffHooks>::CLUSTER,
            <LightHooks as LevelControlHooks>::CLUSTER,
            <LightHooks as ColorControlHooks>::CLUSTER,
        ),
    )
}

/// Everything Home can ask of one light. The clusters refer to each other and live until
/// the program ends, so they are leaked.
pub fn handler_of(
    light: &BridgedLight,
    matter: &'static Matter<'static>,
    mut rand: impl Rng,
) -> impl AsyncHandler + 'static {
    type Hooks = &'static LightHooks;

    let endpoint = light.endpoint;
    let hooks: Hooks = leak(LightHooks::new(light.sync.clone()));
    let [on_off_key, level_key, color_key] = storage_keys(endpoint);
    let on_off: &OnOffHandler<Hooks, Hooks> = leak(OnOffHandler::new(
        Dataver::new_rand(&mut rand),
        endpoint,
        on_off_key,
        hooks,
    ));
    let level: &LevelControlHandler<Hooks, Hooks> = leak(LevelControlHandler::new(
        Dataver::new_rand(&mut rand),
        endpoint,
        level_key,
        hooks,
    ));
    let color: &ColorControlHandler<Hooks, Hooks, Hooks> = leak(ColorControlHandler::new(
        Dataver::new_rand(&mut rand),
        endpoint,
        color_key,
        hooks,
    ));
    on_off.init(Some(level));
    level.init(Some(on_off));
    color.init(Some(on_off));

    EmptyHandler
        .chain(
            |_, cluster| cluster == DescHandler::CLUSTER.id,
            Async(DescHandler::new(Dataver::new_rand(&mut rand)).adapt()),
        )
        .chain(
            |_, cluster| cluster == identify::CLUSTER.id,
            Async(IdentifyHandler::new_with(Dataver::new_rand(&mut rand), hooks).adapt()),
        )
        .chain(
            |_, cluster| cluster == GroupsHandler::CLUSTER.id,
            Async(GroupsHandler::new(Dataver::new_rand(&mut rand), matter).adapt()),
        )
        .chain(
            |_, cluster| cluster == BridgedInfo::CLUSTER.id,
            Async(
                BridgedInfo::new(
                    Dataver::new_rand(&mut rand),
                    endpoint,
                    &light.name,
                    light.id.to_string(),
                    hooks,
                )
                .adapt(),
            ),
        )
        .chain(
            |_, cluster| cluster == <LightHooks as OnOffHooks>::CLUSTER.id,
            Async(on_off::HandlerAdaptor(on_off)),
        )
        .chain(
            |_, cluster| cluster == <LightHooks as LevelControlHooks>::CLUSTER.id,
            Async(level_control::HandlerAdaptor(level)),
        )
        .chain(
            |_, cluster| cluster == <LightHooks as ColorControlHooks>::CLUSTER.id,
            Async(color_control::HandlerAdaptor(color)),
        )
}

/// Each cluster stores its settings under a key of its own.
fn storage_keys(endpoint: u16) -> [u16; 3] {
    let first = VENDOR_KEYS_START + endpoint * 3;
    [first, first + 1, first + 2]
}

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

/// Routes every request to the light it is meant for.
pub struct LightDevices<H> {
    /// Each light's endpoint number and handler.
    pub lights: Vec<(u16, H)>,
}

impl<H: AsyncHandler> LightDevices<H> {
    fn addressed_by(&self, ctx: &impl MatchContext) -> Result<&H, Error> {
        self.lights
            .iter()
            .find(|(endpoint, _)| ctx.endpt() == Some(*endpoint))
            .map(|(_, handler)| handler)
            .ok_or_else(|| ErrorCode::EndpointNotFound.into())
    }
}

impl<H: AsyncHandler> AsyncHandler for LightDevices<H> {
    async fn read(&self, ctx: impl ReadContext, reply: impl ReadReply) -> Result<(), Error> {
        self.addressed_by(&ctx)?.read(ctx, reply).await
    }

    async fn write(&self, ctx: impl WriteContext) -> Result<(), Error> {
        self.addressed_by(&ctx)?.write(ctx).await
    }

    async fn invoke(&self, ctx: impl InvokeContext, reply: impl InvokeReply) -> Result<(), Error> {
        self.addressed_by(&ctx)?.invoke(ctx, reply).await
    }

    fn bump_dataver(&self, ctx: impl MatchContext) {
        for (endpoint, handler) in &self.lights {
            if ctx.endpt().is_none_or(|addressed| addressed == *endpoint) {
                handler.bump_dataver(&ctx);
            }
        }
    }

    fn lifecycle(&self, ctx: impl HandlerContext, op: LifecycleOp) -> Result<(), Error> {
        for (_, handler) in &self.lights {
            handler.lifecycle(&ctx, op)?;
        }
        Ok(())
    }

    /// Runs the background work of all lights until the first one fails.
    async fn run(&self, ctx: impl HandlerContext) -> Result<(), Error> {
        let tasks: Box<[_]> = self
            .lights
            .iter()
            .map(|(_, handler)| handler.run(&ctx))
            .collect();
        select_slice(Box::into_pin(tasks).as_mut()).await.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_clusters_share_a_storage_key() {
        let keys = [2, 3].map(|endpoint| storage_keys(endpoint).map(|key| key - VENDOR_KEYS_START));
        assert_eq!(keys, [[6, 7, 8], [9, 10, 11]]);
    }
}
