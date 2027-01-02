//! The lowering of a collection to the effect records and to the route flags and knob defaults of the effects' DSP rows.
use super::*;
use crate::image::{KIND_EFFECT, KNOB_BIPOLAR, KNOB_STEPPED, LEN_EFFECT, SERVICE_EFFECT};
use dkheader::{FXF_DEFAULT_SEND, FXF_NOMASTER, FXF_SEND};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::Status;
use dkrt_abi::service::RecordSink;
use dkrt_sdk::*;
use dkrt_svc_rows::text_field::len_of;

/// The id of an effect of the collection: the keys table row at its index.
pub fn fx_id(keys: &KeysCopy, f: &CFx) -> u32 {
    keys.keys_of(SERVICE_EFFECT, KIND_EFFECT)
        .get(f.index as usize)
        .copied()
        .unwrap_or(0)
}

/// Lower the collection into `o`: the EFFECT record of each effect (its tab label is the first three characters of its short name). `o` without a buffer only measures. The
/// errors are refusals of the commit.
pub fn lower(b: &Collection, keys: &KeysCopy, o: &mut RecordSink) -> Result<(), Status> {
    let mut f = 0;
    while f < b.nf {
        let fx = &b.fxs[f];
        let mut knobs = [0usize; FX_KNOBS];
        let mut n = 0;
        let mut i = 0;
        while i < b.nparam {
            if usize::from(b.params[i].fx) == f {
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
        let mut j = 0;
        while j < FX_SHORT && j < len_of(&fx.short) {
            tab[j] = fx.short[j];
            j += 1;
        }
        o.text(&tab, 8);
        o.text(&fx.name, TEXT);
        let mut j = 0;
        while j < FX_KNOBS {
            if j < n {
                let q = &b.params[knobs[j]];
                if len_of(&q.name) >= TEXT || len_of(&q.short) > 6 {
                    return Err(E_FORMAT);
                }
                o.p32(j as u32); // position: the knob's place in the list
                let mut display = if q.kind == DK_BIPOLAR {
                    KNOB_BIPOLAR
                } else {
                    0
                };
                if q.stepped {
                    display |= KNOB_STEPPED;
                }
                o.p32(display);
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
        f += 1;
    }
    Ok(())
}

/// The route flags of the DSP effect record (`FXF_*`) for the routes `allowed` and the first one `def`.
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

/// The words p0 .. of an effect's row: the defaults of the knobs of its page (float bits), 0 after them.
pub fn fx_defaults(b: &Collection, f: usize) -> [u32; 8] {
    let mut out = [0u32; 8];
    let mut n = 0;
    let mut i = 0;
    while i < b.nparam {
        if usize::from(b.params[i].fx) == f && n < 8 {
            out[n] = b.params[i].fdef;
            n += 1;
        }
        i += 1;
    }
    out
}
