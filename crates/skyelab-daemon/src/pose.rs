//! The version hello answers with. A debug build may pose as an older minor (`SKYELAB_VERIFY_PROTOCOL_MINOR`), so
//! a live check can see how a client treats an older machine; a release build has no way to.

use skyelab_protocol::{RpcError, Version};

#[cfg(debug_assertions)]
static MINOR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

/// Debug builds only: every daemon in this process says protocol `major.minor` in hello from now on (the first
/// call sets it). A minor newer than this build's, or a second, different one, is refused.
#[cfg(debug_assertions)]
pub fn pose_protocol_minor(minor: u32) -> anyhow::Result<()> {
    let own = skyelab_protocol::VERSION;
    anyhow::ensure!(
        minor <= own.minor,
        "can't pose as protocol {}.{minor}, newer than this build's {}.{}",
        own.major,
        own.major,
        own.minor
    );
    let set = *MINOR.get_or_init(|| minor);
    anyhow::ensure!(
        set == minor,
        "already posing as protocol {}.{set}",
        own.major
    );
    Ok(())
}

/// [`skyelab_protocol::negotiate`], with the posed minor when there is one.
pub(crate) fn negotiate(client: Version) -> Result<Version, RpcError> {
    let version = skyelab_protocol::negotiate(client)?;
    #[cfg(debug_assertions)]
    if let Some(&minor) = MINOR.get() {
        return Ok(Version { minor, ..version });
    }
    Ok(version)
}
