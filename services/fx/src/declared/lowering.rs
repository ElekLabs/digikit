//! The lowering of a collection to the effect records, and the checks of the commit that need only the collection.
use super::*;
use crate::image::{KIND_EFFECT, LEN_EFFECT, SERVICE_EFFECT};
use dkheader::{FXF_DEFAULT_SEND, FXF_NOMASTER, FXF_SEND};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::Status;
use dkrt_abi::service::RecordSink;
use dkrt_sdk::*;
use dkrt_svc_rows::builder::len_of;

/// The id of an effect of the collection: the keys table row at its index.
pub fn fx_id(keys: &KeysCopy, f: &CFx) -> u32 {
    keys.keys_of(SERVICE_EFFECT, KIND_EFFECT)
        .get(f.index as usize)
        .copied()
        .unwrap_or(0)
}

/// Lower the collection into `o`: the EFFECT record of each effect with a page (its tab label is the first three characters of its short name). `o` without a buffer only
/// measures. The errors are refusals of the commit.
pub fn lower(b: &Build, keys: &KeysCopy, o: &mut RecordSink) -> Result<(), Status> {
    if b.err != 0 {
        return Err(b.err);
    }
    let mut f = 0;
    while f < b.nf {
        let fx = &b.fxs[f];
        if fx.page >= 0 {
            let g = &b.pages[fx.page as usize];
            let mut knobs = [0usize; FX_KNOBS];
            let mut n = 0;
            let mut i = 0;
            while i < b.nparam {
                if b.params[i].page as i32 == fx.page {
                    if n >= FX_KNOBS {
                        return Err(E_FORMAT);
                    }
                    knobs[n] = i;
                    n += 1;
                }
                i += 1;
            }
            o.head(SERVICE_EFFECT, KIND_EFFECT, LEN_EFFECT as usize);
            o.p32(fx.index); // the effect record of the DSP section: the keys table order
            o.p32(fx.mix); // MIX default
            o.p32(n as u32);
            o.p32(fx_id(keys, fx));
            let mut tab = [0u8; 8];
            let label = if len_of(&g.short) > 0 {
                &g.short
            } else {
                &fx.short
            };
            let mut j = 0;
            while j < FX_SHORT && j < len_of(label) {
                tab[j] = label[j];
                j += 1;
            }
            o.text(&tab, 8);
            o.text(&g.name, TEXT);
            let mut j = 0;
            while j < FX_KNOBS {
                if j < n {
                    let q = &b.params[knobs[j]];
                    if len_of(&q.name) >= TEXT || len_of(&q.short) > 6 {
                        return Err(E_FORMAT);
                    }
                    o.p32(j as u32); // position: the knob's place in the list
                    o.p32(if q.kind == DK_BIPOLAR { 1 } else { 0 });
                    o.p32(q.fmin);
                    o.p32(q.fmax);
                    o.p32(q.fdef);
                    o.text(&q.name, TEXT);
                    o.text(&q.short, 8);
                } else {
                    o.text(&[], 52);
                }
                j += 1;
            }
        }
        f += 1;
    }
    Ok(())
}

/// The route flags of the DSP effect record (`FXF_*`) for `dk_fx_set_routes(allowed, def)`.
pub fn fx_flags(allowed: u32, def: u32) -> u32 {
    let mut f = 0;
    if allowed & ROUTE_SEND != 0 {
        f |= FXF_SEND;
    }
    if allowed & ROUTE_MASTER == 0 {
        f |= FXF_NOMASTER;
    }
    if def == ROUTE_SEND {
        f |= FXF_DEFAULT_SEND;
    }
    f
}

/// The flags of effect `fx` of the collection: `dk_fx_set_routes` when it was called, else the master only (allowed and default MASTER).
pub fn fx_flags_of_decl(fx: &CFx) -> u32 {
    if fx.routes_set {
        fx_flags(fx.allowed, fx.def)
    } else {
        fx_flags(ROUTE_MASTER, ROUTE_MASTER)
    }
}

/// The words p0 .. of an effect's row: the defaults of the knobs of its page (float bits), 0 after them.
pub fn fx_defaults(b: &Build, f: usize) -> [u32; 8] {
    let mut out = [0u32; 8];
    let fx = &b.fxs[f];
    if fx.page < 0 {
        return out;
    }
    let mut n = 0;
    let mut i = 0;
    while i < b.nparam {
        if b.params[i].page as i32 == fx.page && n < 8 {
            out[n] = b.params[i].fdef;
            n += 1;
        }
        i += 1;
    }
    out
}

// ---- the commit checks ---------------------------------------------------------------------------------------------------------

/// The checks of 6.3 that need only the collection and the header's keys table. Returns OK or the refusal. An effect id that is twice in the file or in another loaded module
/// is the planner's refusal (`E_PLAN_KEY`, at the boot and at a live load or reload), not this check's.
pub fn check_commit(b: &Build, keys: &KeysCopy) -> i32 {
    if b.err != 0 {
        return b.err;
    }
    // every effect index of a builder call is a row of the keys table
    let mut i = 0;
    while i < b.nf {
        if b.fxs[i].index as usize >= keys.keys_of(SERVICE_EFFECT, KIND_EFFECT).len() {
            return E_DECL_ID;
        }
        i += 1;
    }
    OK
}

// ---- the commit (Records::commit) ---------------------------------------------------------------------------------------------
