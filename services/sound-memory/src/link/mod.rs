//! The road to the DSP, link port 0: `port` what a fill needs of it, `lp0` one frame on the port, `wire` the words of a frame and of the
//! answer, `page_link` the stop and wait of one fill.
#[cfg(test)]
mod fake_link;
mod lp0;
mod page_link;
mod port;
mod wire;

#[cfg(test)]
pub use fake_link::FakeLink;
pub use lp0::{send_frame, Lp0Port};
pub use page_link::{Broken, Next, PageLink};
pub use port::Link;
#[cfg(test)]
pub use wire::{tag_last, ACK_MAGIC, ACK_VERSION, ACK_XOR, ERR_SEQ, ERR_TAG, TAG_PAGE};
pub use wire::{Ack, TAG_ASK};
