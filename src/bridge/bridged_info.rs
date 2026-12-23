//! What Home learns about a light besides its state: its name and whether it answers.

use rs_matter::dm::clusters::decl::bridged_device_basic_information::{
    AttributeId, ClusterHandler, FULL_CLUSTER, HandlerAdaptor, KeepActiveRequest,
};
use rs_matter::dm::{Cluster, Dataver, HandlerContext, InvokeContext, ReadContext};
use rs_matter::error::{Error, ErrorCode};
use rs_matter::tlv::{TLVBuilderParent, Utf8StrBuilder};
use rs_matter::with;

use super::hooks::LightHooks;
use crate::sync::{Aspect, Reachability};

/// The longest name Matter allows.
const MAX_BYTES: usize = 32;

pub struct BridgedInfo {
    dataver: Dataver,
    endpoint: u16,
    name: String,
    unique_id: String,
    hooks: &'static LightHooks,
}

impl BridgedInfo {
    pub fn new(
        dataver: Dataver,
        endpoint: u16,
        name: &str,
        unique_id: String,
        hooks: &'static LightHooks,
    ) -> Self {
        Self {
            dataver,
            endpoint,
            name: shortened(name).to_owned(),
            unique_id,
            hooks,
        }
    }

    pub fn adapt(self) -> HandlerAdaptor<Self> {
        HandlerAdaptor(self)
    }
}

fn shortened(name: &str) -> &str {
    &name[..name.floor_char_boundary(MAX_BYTES)]
}

impl ClusterHandler for BridgedInfo {
    const CLUSTER: Cluster<'static> = FULL_CLUSTER
        .with_attrs(with!(required; AttributeId::NodeLabel | AttributeId::UniqueID))
        .with_cmds(with!());

    fn dataver(&self) -> u32 {
        self.dataver.get()
    }

    fn dataver_changed(&self) {
        self.dataver.changed();
    }

    async fn run(&self, ctx: impl HandlerContext) -> Result<(), Error> {
        // Handlers run once rs-matter has started the clusters of the light.
        self.hooks.start();
        loop {
            self.hooks.sync().changed(Aspect::Reachability).await;
            ctx.notify_attr_changed(self.endpoint, Self::CLUSTER.id, AttributeId::Reachable as _);
        }
    }

    fn reachable(&self, _ctx: impl ReadContext) -> Result<bool, Error> {
        Ok(self.hooks.sync().reachability() == Reachability::Reachable)
    }

    fn unique_id<P: TLVBuilderParent>(
        &self,
        _ctx: impl ReadContext,
        builder: Utf8StrBuilder<P>,
    ) -> Result<P, Error> {
        Ok(builder.set(&self.unique_id)?)
    }

    fn node_label<P: TLVBuilderParent>(
        &self,
        _ctx: impl ReadContext,
        builder: Utf8StrBuilder<P>,
    ) -> Result<P, Error> {
        Ok(builder.set(&self.name)?)
    }

    fn handle_keep_active(
        &self,
        _ctx: impl InvokeContext,
        _request: KeepActiveRequest<'_>,
    ) -> Result<(), Error> {
        Err(ErrorCode::CommandNotFound.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_are_cut_between_characters() {
        assert_eq!(shortened("Desk"), "Desk");
        assert_eq!(shortened(&"a".repeat(40)), "a".repeat(32));
        assert_eq!(shortened(&"ä".repeat(20)), "ä".repeat(16));
        assert_eq!(shortened(&format!("a{}", "ä".repeat(20))).len(), 31);
    }
}
