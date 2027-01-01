//! `PageLink`: the sender's view of the DSP for one transfer: stop and wait, every wait bounded by the block clock (1500 a second).
use super::wire::{
    page_tag, tag_last, Ack, ERR_SEQ, ERR_TAG, STATUS_ARMED, STATUS_DEAD, STATUS_ERROR,
};

/// 200 ms: the receiver must answer before the first page of a load.
const ARMED_BLOCKS: u32 = 300;
/// 50 ms: one page must be acknowledged, and a request without an answer is sent again.
const ACK_BLOCKS: u32 = 75;
const RESENDS: u32 = 3;

/// What the sender does next.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Next {
    Wait,
    /// Send the request for the acknowledgement.
    Ask,
    /// The receiver is armed: a new page may go.
    Ready,
    /// The page in flight is acknowledged.
    Acked,
    /// The acknowledgement is late: send the same page again.
    Resend,
}

/// Why the transfer cannot go on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Broken {
    Timeout,
    /// The receiver is dead until the next boot.
    Dead,
    /// The receiver rejected a tag.
    Tag,
    /// Another receiver error.
    Receiver,
}

#[derive(Default)]
pub struct PageLink {
    /// The tag in flight; `None` when every page sent is acknowledged.
    flight: Option<u32>,
    /// The counters as of the last `Ready` or `Acked` acknowledgement.
    base: Ack,
    sent_at: u32,
    /// The clock of the last progress: the start, an armed receiver, an acknowledgement.
    progress_at: u32,
    resends: u32,
    asked_at: Option<u32>,
}

impl PageLink {
    pub fn new(now: u32) -> Self {
        PageLink {
            progress_at: now,
            ..Default::default()
        }
    }

    /// The tag of the next new page: one more than the last accepted sequence number, so a load that gave up after a lost page starts right.
    pub fn next_tag(&self, page: u32) -> u32 {
        page_tag((self.base.last >> 8) + 1, page)
    }

    /// `tag` was handed to the sender.
    pub fn sent(&mut self, tag: u32, now: u32) {
        self.flight = Some(tag);
        self.sent_at = now;
        self.resends = 0;
    }

    /// The page in flight was sent again.
    pub fn resent(&mut self, now: u32) {
        self.sent_at = now;
        self.resends += 1;
    }

    /// One look: `ack` is `None` when the record held no good acknowledgement.
    pub fn poll(&mut self, now: u32, ack: Option<Ack>) -> Result<Next, Broken> {
        if ack.is_some_and(|a| a.status == STATUS_DEAD) {
            return Err(Broken::Dead);
        }
        let Some(tag) = self.flight else {
            if let Some(a) = ack.filter(|a| a.status == STATUS_ARMED || a.status == STATUS_ERROR) {
                self.base = a;
                self.progress_at = now;
                return Ok(Next::Ready);
            }
            if now.wrapping_sub(self.progress_at) >= ARMED_BLOCKS {
                return Err(Broken::Timeout);
            }
            if self
                .asked_at
                .is_none_or(|at| now.wrapping_sub(at) >= ACK_BLOCKS)
            {
                self.asked_at = Some(now);
                return Ok(Next::Ask);
            }
            return Ok(Next::Wait);
        };
        if let Some(a) = ack {
            if a.status == STATUS_ERROR && a.errcount != self.base.errcount {
                return Err(if a.error == ERR_TAG || a.error == ERR_SEQ {
                    Broken::Tag
                } else {
                    Broken::Receiver
                });
            }
            if a.status == STATUS_ARMED
                && a.count == self.base.count.wrapping_add(1)
                && a.last == tag_last(tag)
            {
                self.flight = None;
                self.base = a;
                self.progress_at = now;
                return Ok(Next::Acked);
            }
        }
        if now.wrapping_sub(self.sent_at) < ACK_BLOCKS {
            Ok(Next::Wait)
        } else if self.resends < RESENDS {
            Ok(Next::Resend)
        } else {
            Err(Broken::Timeout)
        }
    }

    /// The tag in flight, for a resend.
    pub fn flight(&self) -> Option<u32> {
        self.flight
    }
}

#[cfg(test)]
mod tests;
