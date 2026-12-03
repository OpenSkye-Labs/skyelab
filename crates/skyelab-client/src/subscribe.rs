//! The calls that open a pushed stream: the shell (1.7) and the machine's resources (1.9).

use skyelab_protocol::{Call, MachineResources, Reply};

use crate::{Client, Pending, ShellFeed, conn};

impl Client {
    /// The environment's projects and threads, then every change to them (protocol 1.7), so a list never polls.
    /// One stream per client: the newest subscribe wins, an older one's changes end at once. An environment older
    /// than 1.7 is never asked (checked on the connection the call goes out on): it fails with a `NotWired` error;
    /// list it with `list_projects` and `list_threads` instead.
    pub fn subscribe_shell(&self) -> Pending<ShellFeed> {
        let (reply, rx) = flume::bounded(1);
        self.command(conn::Command::SubscribeShell { reply });
        Pending(rx)
    }

    /// The environment's providers, models, accounts and usage limits (protocol 1.9), bounded and cleaned; each later
    /// change arrives as [`crate::Update::Resources`] until the connection drops (subscribe again after a reconnect). An
    /// environment older than 1.9 is never asked: it fails here with a `NotWired` error that says to update SkyeLab there.
    pub fn subscribe_resources(&self) -> Pending<MachineResources> {
        if let Some(refused) =
            self.older_than(skyelab_protocol::RESOURCES_SINCE_MINOR, "machine resources")
        {
            return refused;
        }
        self.call(Call::SubscribeResources, |r| match r {
            Reply::Resources(r) => Some(r.bounded()),
            _ => None,
        })
    }
}
