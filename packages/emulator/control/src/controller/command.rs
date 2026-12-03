//! The messages the controller thread takes: the webview commands and the protocol's RPC requests, and the reply channels they carry.

use super::*;

pub type Reply = mpsc::Sender<Result<Snapshot, String>>;

pub type JsonReply = mpsc::Sender<Result<Value, String>>;

pub type RpcReply = mpsc::Sender<RpcResult>;

/// What a host sends the controller. The first group is the desktop app's
/// webview protocol (session-checked, one `Snapshot` per answer); `Rpc` is the
/// control protocol.
pub enum Command {
    Diagnostics {
        session: u64,
        reply: JsonReply,
    },
    AudioStatus {
        session: u64,
        reply: JsonReply,
    },
    Startup {
        reply: Reply,
    },
    Load {
        session: u64,
        bytes: Vec<u8>,
        card: Option<PathBuf>,
        reply: Reply,
    },
    Restart {
        session: u64,
        next_session: u64,
        reply: Reply,
    },
    Step {
        session: u64,
        budget: u32,
        reply: Reply,
    },
    Button {
        session: u64,
        code: u8,
        down: bool,
        reply: Reply,
    },
    Turn {
        session: u64,
        encoder: u8,
        detents: i32,
        reply: Reply,
    },
    Tap {
        session: u64,
        code: u8,
        hold: u32,
        reply: Reply,
    },
    Stop {
        session: u64,
        reply: Reply,
    },
    Rpc {
        method: String,
        params: Value,
        reply: RpcReply,
    },
}
