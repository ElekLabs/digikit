//! Whom to blame for a stop: what the replies after the stop show of where the DSP was (who runs now, and from the table, when somebody asked for it,
//! the breadcrumb, the module step and the sites with a call pending), and the distinct replies seen.
use super::reply::Reply;
use crate::hooks;
use dkrt_sdk::fault::{
    DIAG_WORDS, SITE_FX_MASTER, SITE_FX_SEND, SITE_NONE, SITE_VOICE, SITE_VOICE_ROW, STAGE_CALL,
};
use dkrt_sdk::reply::{Who, UNKNOWN};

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
    /// The last `who` byte of a reply that names something: the module that had not returned.
    m_who: u32,
    /// Whether any reply of the stop carried the table: without it the step is not known.
    m_table: bool,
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
            m_who: 0,
            m_table: false,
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
        self.m_who = 0;
        self.m_table = false;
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

    /// What a reply of the stopped DSP adds to the picture: who runs now, and from its table the module step (the block tail copies it into the record,
    /// so it is the step of the last block that ended; a step stored in the call that stopped the DSP is lost with the core) and the sites with a call
    /// pending.
    fn merge(&mut self, reply: &Reply) {
        if Who::of(reply.who()) != Who::Unknown {
            self.m_who = reply.who();
        }
        if !reply.has_table() {
            return;
        }
        self.m_table = true;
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

    /// The module step the replies showed (0: the module stored none); `UNKNOWN` when no reply carried the table.
    pub(crate) fn step(&self) -> u32 {
        if self.m_table {
            self.m_step
        } else {
            UNKNOWN
        }
    }

    /// The first reply seen after the stop, the one the hang record carries.
    pub(crate) fn first_reply(&self) -> [u32; DIAG_WORDS] {
        self.seen[0]
    }

    /// Where the stop was: (site, stage, id, last, module).
    pub(crate) unsafe fn site(&self) -> (u32, u32, u32, u32, Option<usize>) {
        hang_site(self.m_who, self.m_fx, self.m_voice, self.stop_crumb)
    }
}

/// The site of a stop: (site, stage, id, last, module). Who runs now comes first: it is in every record, so it is there when nobody had asked for the
/// table; the table adds the voice's machine type. Without it, a call pending in the table's breadcrumbs. The site word names the route an effect ran
/// on; the module behind its row is the same for both. With none of these the stop was in the core or its module is not known, and the site is
/// `SITE_NONE`; with no package, no module is behind any site.
#[inline(always)]
pub(crate) unsafe fn hang_site(
    m_who: u32,
    m_fx: u32,
    m_voice: u32,
    stop_crumb: u32,
) -> (u32, u32, u32, u32, Option<usize>) {
    match Who::of(m_who) {
        Who::Machine { row } => {
            let ty = if m_voice != 0 { m_voice >> 16 } else { UNKNOWN };
            let module = hooks::watch_attribute(SITE_VOICE_ROW, row << 16);
            return (SITE_VOICE, STAGE_CALL, ty, m_who, module);
        }
        Who::Effect { row, route } => {
            let site = if route == 0 {
                SITE_FX_MASTER
            } else {
                SITE_FX_SEND
            };
            // a fault's id at an effect site is the byte offset of the row in the effect table
            let off = row * 4 * dkrt_abi::dsp::FX_ROW_WORDS;
            let module = hooks::watch_attribute(site, off);
            return (site, STAGE_CALL, off, m_who, module);
        }
        Who::Unknown => {}
    }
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
