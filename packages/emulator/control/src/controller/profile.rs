//! The CF and SHARC profilers: which core a request names and the peer it needs.

use super::*;

/// The ColdFire core a `cf.profile` call addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "cf-profile"), allow(dead_code))]
pub(super) enum CfCore {
    Main,
    Peer,
}

#[cfg_attr(not(feature = "cf-profile"), allow(dead_code))]
impl CfCore {
    pub(super) fn parse(core: Option<&str>) -> Result<Self, RpcError> {
        match core {
            None | Some("main") => Ok(Self::Main),
            Some("peer") => Ok(Self::Peer),
            Some(other) => Err(RpcError::bad_params(format!(
                "core is \"main\" or \"peer\", not \"{other}\""
            ))),
        }
    }
}

/// The peer profile needs a peer core in the runtime (its presence comes from the device profile).
#[cfg_attr(not(feature = "cf-profile"), allow(dead_code))]
pub(super) fn require_peer(has_peer_cpu: bool) -> Result<(), RpcError> {
    if has_peer_cpu {
        Ok(())
    } else {
        Err(RpcError::bad_params(
            "no peer CPU in this runtime (the device has none, or it runs the mailbox responder)",
        ))
    }
}

#[cfg(all(test, feature = "sharc"))]
mod tests;
