//! The load queue and the state machine that sends an image and its rows through the link queue, one step per UI-loop pass.

use super::{ds, retained, SharcHost};
use crate::package::dsp_host::{col, Advance};
use crate::package::handlers::ServiceTable;
use crate::package::resident::arena;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::dsp::*;
use dkrt_abi::link::{LinkResult, Owner, Sequence, Stream, Ticket, SEQ_MAX};
use dkrt_sdk::*;

/// Take the load of record `rec` out of the queue behind the one in flight (its image buffer goes back to the arena). False when `rec` is not waiting. The load in
/// flight is not touched here: the loader ends it through `fail_done`.
pub(super) unsafe fn dequeue(rec: usize) -> bool {
    let d = ds();
    let mut i = 0;
    while i < d.nwait as usize {
        if col().waiting[i].rec as usize == rec {
            if !col().waiting[i].send_buf.is_null() {
                arena::free(col().waiting[i].send_buf);
            }
            let mut k = i + 1;
            while k < d.nwait as usize {
                col().waiting[k - 1] = col().waiting[k];
                k += 1;
            }
            d.nwait -= 1;
            return true;
        }
        i += 1;
    }
    false
}

// ---- the state machine --------------------------------------------------------------------------------------------------------

/// Hand a load over to the state machine: the CF side is complete and described by `p`; `reserve` has run for `p.rec`.
pub(super) unsafe fn launch(mut p: Pending) {
    // A prepared reservation, if any, must remain owned after global retention.
    if retained() {
        return;
    }
    let d = ds();
    p.send_base = d.send_base;
    p.send_len = d.send_len;
    p.send_buf = d.send_buf;
    d.send_buf = DevAddr::NULL;
    if d.phase == PH_IDLE && d.nwait == 0 {
        start(p);
    } else {
        col().waiting[d.nwait as usize] = p;
        d.nwait += 1;
    }
}

unsafe fn start(p: Pending) {
    let d = ds();
    d.pending = p;
    d.phase = PH_SEND;
    d.ticks = 0;
    d.step = 0;
    d.ticket = 0;
    d.slot_run = 0;
    d.transfers += 1;
}

/// The load in progress is over: start the next waiting one, or go idle.
unsafe fn next_job() {
    if retained() {
        return;
    }
    let d = ds();
    if d.nwait > 0 {
        let p = col().waiting[0];
        let mut k = 1;
        while k < d.nwait as usize {
            col().waiting[k - 1] = col().waiting[k];
            k += 1;
        }
        d.nwait -= 1;
        start(p);
    } else {
        d.phase = PH_IDLE;
    }
}

/// The loader took the failed load's module down (`reclaimed`: it did, else the DSP state stays retained) and told the boot: finish the failure.
pub(super) unsafe fn fail_done(reclaimed: bool, code: i32) {
    let d = ds();
    d.failures += 1;
    crate::package::resident::state::st().last_result = code;
    if !reclaimed {
        d.phase = PH_RETAINED;
        return;
    }
    if !d.pending.send_buf.is_null() {
        arena::free(d.pending.send_buf);
        d.pending.send_buf = DevAddr::NULL;
    }
    next_job();
}

/// The loader listed the loaded module and told the boot: start the next waiting load or go idle.
pub(super) unsafe fn loaded_done() {
    crate::package::resident::state::st().last_result = OK;
    next_job();
}

impl SharcHost {
    /// Advance the load in progress by what is ready now, over the services `l`. Called once per UI-loop pass. Once the code of a service file is acknowledged and its
    /// rows are in, its slots are written last, as one sequence (the stubs of the image take the stock path until then).
    pub(crate) unsafe fn step(&mut self, l: ServiceTable) -> Advance {
        let d = ds();
        if d.magic != STATE_MAGIC {
            return Advance::Pending;
        }
        if d.phase == PH_IDLE || d.phase == PH_RETAINED {
            return Advance::Pending;
        }
        d.ticks = d.ticks.saturating_add(1);
        if d.phase == PH_QUARANTINE {
            if loader_result() != LinkResult::Pending {
                d.ticket = 0;
                return Advance::Failed(E_DSP_XFER);
            }
            return Advance::Pending;
        }
        if d.ticks > GUARD_TICKS {
            if d.ticket != 0 && loader_result() == LinkResult::Pending {
                d.phase = PH_QUARANTINE;
                return Advance::Pending;
            }
            d.ticket = 0;
            return Advance::Failed(E_DSP_XFER);
        }
        loop {
            match d.phase {
                PH_SEND => {
                    if d.ticket == 0 {
                        let stream = Stream::Bulk {
                            dst: d.pending.send_base,
                            src: d.pending.send_buf.ptr::<u8>() as *const u8,
                            len: d.pending.send_len,
                        };
                        if let Some(t) = crate::package::link::lk().submit(Owner::Loader, &stream) {
                            d.ticket = t.id as u32;
                        }
                        return Advance::Pending;
                    }
                    match loader_result() {
                        LinkResult::Pending => return Advance::Pending,
                        LinkResult::Done => {
                            d.ticket = 0;
                            arena::free(d.pending.send_buf);
                            d.pending.send_buf = DevAddr::NULL;
                            d.phase = PH_ROWS;
                            d.step = 0;
                            d.ticks = 0;
                        }
                        _ => {
                            d.ticket = 0;
                            return Advance::Failed(E_DSP_XFER);
                        }
                    }
                }
                PH_ROWS => {
                    if d.ticket == 0 {
                        // the next row of the module, in claim order, as one sequence (`DspPart::row_step` gives its steps; the last one publishes it)
                        let mut seq = Sequence::new();
                        let mut n = 0u32;
                        loop {
                            let mut want = d.step + n;
                            match l.dsp_row_step(d.pending.rec as usize, &mut want, true) {
                                None => break,
                                Some(w) => {
                                    if w.has_undo {
                                        seq.push_undo(w.win, w.word, w.value, w.undo);
                                    } else {
                                        seq.push(w.win, w.word, w.value);
                                    }
                                    if let Some(flag) = w.published {
                                        seq.set_mark(flag as *mut u8, n as usize);
                                    }
                                    n += 1;
                                    if w.last || n as usize >= SEQ_MAX {
                                        break;
                                    }
                                }
                            }
                        }
                        if n == 0 {
                            // a service file's DSP code is acknowledged and it has no more rows: its slots are written last, as one sequence (the DSP backend of the
                            // installer): the stubs of the image take the stock path until then
                            if d.slot_run == 0 {
                                d.slot_run = 1;
                                if let Some(seq) = self.write_slots(d.pending.rec as u8) {
                                    if let Some(t) = crate::package::link::lk()
                                        .submit(Owner::Loader, &Stream::Sequence(seq))
                                    {
                                        d.ticket = t.id as u32;
                                        d.row_steps = 0;
                                        return Advance::Pending;
                                    }
                                    d.slot_run = 0;
                                    return Advance::Pending;
                                }
                            }
                            // every row is in: list the machine
                            return Advance::Loaded;
                        }
                        if let Some(t) =
                            crate::package::link::lk().submit(Owner::Loader, &Stream::Sequence(seq))
                        {
                            d.ticket = t.id as u32;
                            d.row_steps = n;
                        }
                        return Advance::Pending;
                    }
                    match loader_result() {
                        LinkResult::Pending => return Advance::Pending,
                        LinkResult::Done => {
                            d.ticket = 0;
                            d.step += d.row_steps;
                            d.row_writes += d.row_steps;
                            d.ticks = 0;
                        }
                        _ => {
                            d.ticket = 0;
                            return Advance::Failed(E_DSP_XFER);
                        }
                    }
                }
                _ => return Advance::Pending,
            }
        }
    }
}

/// The result of the loader's request in flight (`Gone` without one). A terminal result is taken.
unsafe fn loader_result() -> LinkResult {
    let d = ds();
    if d.ticket == 0 {
        return LinkResult::Gone;
    }
    crate::package::link::lk().result(Ticket {
        owner: Owner::Loader,
        id: d.ticket as u16,
    })
}

pub unsafe fn state() -> u32 {
    if ds().phase != PH_IDLE {
        STATE_LOADING
    } else {
        STATE_IDLE
    }
}
