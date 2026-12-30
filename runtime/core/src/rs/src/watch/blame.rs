//! Whom to blame for a stop: what the replies after the stop show of where the DSP was (the breadcrumb, the module step, the sites with a call pending),
//! and the distinct replies seen.
use super::reply::Reply;
use crate::hooks;
use dkrt_sdk::fault::{DIAG_WORDS, SITE_NONE, SITE_VOICE, STAGE_CALL};

/// The distinct replies kept: the stop's own and the other record's (the two reply records of a stopped DSP alternate), with room for two more.
const KEPT: usize = 4;

/// The picture of one stop. Empty until `begin`.
pub(crate) struct Blame {
    /// The breadcrumb (word 14) of the reply that showed the stop.
    stop_crumb: u32,
    /// What the replies seen after the stop showed: the module step, the effect `last` and the voice breadcrumb with a call pending (stage 4). The records of
    /// a stopped DSP alternate; the step is in only one of them.
    m_step: u32,
    m_fx: u32,
    m_voice: u32,
    seen: [[u32; DIAG_WORDS]; KEPT],
    nseen: usize,
}

impl Blame {
    pub(crate) const fn new() -> Self {
        Blame {
            stop_crumb: 0,
            m_step: 0,
            m_fx: 0,
            m_voice: 0,
            seen: [[0; DIAG_WORDS]; KEPT],
            nseen: 0,
        }
    }

    /// The watch decided the DSP stopped on `reply`: start a new picture with it.
    pub(crate) fn begin(&mut self, reply: &Reply) {
        self.stop_crumb = reply.crumb();
        self.seen[0] = *reply.words();
        self.nseen = 1;
        self.m_step = 0;
        self.m_fx = 0;
        self.m_voice = 0;
        self.merge(reply);
    }

    /// A reply after the stop: add what it shows. `true` when it is one not seen yet (and so worth logging).
    pub(crate) fn record(&mut self, reply: &Reply) -> bool {
        if self.stop_crumb == 0 {
            self.stop_crumb = reply.crumb();
        }
        self.merge(reply);
        let mut i = 0;
        while i < self.nseen {
            if self.seen[i] == *reply.words() {
                return false;
            }
            i += 1;
        }
        if self.nseen < self.seen.len() {
            self.seen[self.nseen] = *reply.words();
            self.nseen += 1;
            return true;
        }
        false
    }

    /// What a reply of the stopped DSP adds to the picture: the module step (the block tail copies it into every record, so it is the step of the last block that
    /// ended; a step stored in the call that stopped the DSP is lost with the core), and the sites with a call pending.
    fn merge(&mut self, reply: &Reply) {
        if reply.step() != 0 {
            self.m_step = reply.step();
        }
        if reply.fx_last() & 0xff == STAGE_CALL {
            self.m_fx = reply.fx_last();
        }
        if reply.crumb() & 0xff == STAGE_CALL {
            self.m_voice = reply.crumb();
        }
    }

    /// The breadcrumb of the reply that showed the stop.
    pub(crate) fn crumb(&self) -> u32 {
        self.stop_crumb
    }

    /// The module step the replies showed.
    pub(crate) fn step(&self) -> u32 {
        self.m_step
    }

    /// The first reply seen after the stop, the one the hang record carries.
    pub(crate) fn first_reply(&self) -> [u32; DIAG_WORDS] {
        self.seen[0]
    }

    /// Where the stop was: (site, stage, id, last, module).
    pub(crate) unsafe fn site(&self) -> (u32, u32, u32, u32, Option<usize>) {
        hang_site(self.m_fx, self.m_voice, self.stop_crumb)
    }
}

/// The site of a stop: (site, stage, id, last, module). The site word names the route an effect ran on; the module behind its row is the same for both. With no call pending
/// the stop was in the core itself and the site is `SITE_NONE`; with no package, no module is behind any site.
#[inline(always)]
pub(crate) unsafe fn hang_site(
    m_fx: u32,
    m_voice: u32,
    stop_crumb: u32,
) -> (u32, u32, u32, u32, Option<usize>) {
    if m_fx != 0 {
        let site = (m_fx >> 8) & 0xff;
        let off = m_fx >> 16;
        (
            site,
            m_fx & 0xff,
            off,
            m_fx,
            hooks::watch_attribute(site, off),
        )
    } else if m_voice != 0 {
        let ty = m_voice >> 16;
        (
            SITE_VOICE,
            m_voice & 0xff,
            ty,
            m_voice,
            hooks::watch_attribute(SITE_VOICE, ty),
        )
    } else {
        (SITE_NONE, 0, 0, stop_crumb, None)
    }
}

#[cfg(test)]
mod tests;
