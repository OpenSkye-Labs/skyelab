//! Raising a connection's message limit after hello.

use futures::StreamExt as _;
use futures::stream::{SplitSink, SplitStream};
use tokio_tungstenite::tungstenite::Message;

use crate::Ws;

/// A client must wait for the hello reply before sending more: bytes it sent meanwhile are dropped here.
/// The connection again, reading messages up to `limit`. tokio-tungstenite can't change a live stream's config, so
/// the socket is taken out and wrapped anew; called before anything follows the hello, so no read is lost.
pub(super) async fn widen(
    sink: SplitSink<Ws, Message>,
    stream: SplitStream<Ws>,
    limit: usize,
) -> Option<(SplitSink<Ws, Message>, SplitStream<Ws>)> {
    let socket = sink.reunite(stream).ok()?.into_inner();
    let config = crate::ws_config(limit);
    let ws = Ws::from_raw_socket(
        socket,
        tokio_tungstenite::tungstenite::protocol::Role::Server,
        Some(config),
    );
    Some(ws.await.split())
}
