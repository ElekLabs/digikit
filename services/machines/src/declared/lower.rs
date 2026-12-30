//! Lowering of the collection to records.
use super::*;
use crate::native_words::{NativeSlot, Place, Places};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::service::RecordSink;
use dkrt_sdk::records::{
    KIND_ACTION, KIND_MACHINE, KIND_NATIVE_PAGE, KIND_NATIVE_PAGE_V2, KIND_PAGE, KIND_PARAM_V2,
    LEN_ACTION, LEN_MACHINE, LEN_NATIVE_PAGE, LEN_NATIVE_PAGE_V2, LEN_PAGE, LEN_PARAM_V2,
    SERVICE_ACTION, SERVICE_MACHINE, SERVICE_NATIVE_PAGE, SERVICE_NATIVE_PAGE_V2, SERVICE_PAGE,
    SERVICE_PARAM,
};
use dkrt_sdk::*;
use dkrt_svc_rows::text_field::len_of;

// ---- lowering to records -----------------------------------------------------------------------------------------------------

/// The knob position of a param that has none.
const NO_KNOB: u8 = u8::MAX;

/// How the collection lowers: per machine, the place of each of its words, and the file index of each collected machine param.
pub struct Plan {
    /// file index (PARAM record order) of collection param i
    pub file: [u8; MAX_PA],
    pub nfile: usize,
    /// collection param index of file param k
    pub of_file: [u8; MAX_PA],
    /// knob position of collection param i (the page knob and the table slot of its PARAM record), `NO_KNOB` for a param on a word of the sound
    pub pos: [u8; MAX_PA],
    /// knob position whose frame halfword the voice reads as the word of collection param i (the same as `pos` unless the param is mapped onto the device's tune slot)
    pub vpos: [u8; MAX_PA],
    /// the word of the sound of a param without a knob position, 0 otherwise
    pub native: [u8; MAX_PA],
    /// word of collection param i within its machine
    pub word: [u8; MAX_PA],
    /// the machine a collection param belongs to
    pub machine: [u8; MAX_PA],
}

impl Plan {
    pub const fn new() -> Plan {
        Plan {
            file: [u8::MAX; MAX_PA],
            nfile: 0,
            of_file: [0; MAX_PA],
            pos: [0; MAX_PA],
            vpos: [0; MAX_PA],
            native: [0; MAX_PA],
            word: [0; MAX_PA],
            machine: [0; MAX_PA],
        }
    }
}

/// The `DK_ROLE_*` that marks the machine's pitch offset (`DK_ROLE_TUNE`), and the row template of the stock tune (`DK_ROW_TUNE`).
const ROLE_TUNE: u32 = 1;
/// The sample slot row template (`ROW_SLOT`) stores in the stock row of `ROW_ENCODER` and differs only in the feel of its turn.
pub use dkrt_sdk::rows::ROW_SLOT;
use dkrt_sdk::rows::{ROW_ENCODER, ROW_TUNE};

/// The role (`DK_ROW_*`) whose feel the turn of parameter `q` follows: its row template, `DK_ROW_TUNE` for a parameter lowered onto the stock tune slot.
pub fn feel_role(q: &CParam, p: &Profile) -> u32 {
    if on_tune_slot(q, p) {
        ROW_TUNE
    } else {
        q.row
    }
}

/// Is parameter `q` lowered onto the device's tune slot? A tune-role parameter is when the machine page has a stock TUNE knob (the device data's `tune_slot`, seen as a stock tune
/// row in `tune_code`); on any other device it is an ordinary knob. Key on the profile, never on the device.
pub fn on_tune_slot(q: &CParam, p: &Profile) -> bool {
    q.role == ROLE_TUNE && !p.pages && p.tune_code != 0 && (p.tune_slot as usize) < KNOBS
}

/// Eighths of a semitone for each unit of a tune-role word, as a module reads it for display: the module's own parameter counts 3 (`DK_ROLE_TUNE`: 3/8 of a semitone for each unit), the
/// device's stock TUNE slot counts one semitone for each unit (8). 0 for a parameter of another role. The service owns the mapping; a module needs no device check.
pub fn tune_step(q: &CParam, p: &Profile) -> u8 {
    match (q.role == ROLE_TUNE, on_tune_slot(q, p)) {
        (false, _) => 0,
        (true, true) => 8,
        (true, false) => 3,
    }
}

/// The key of a machine of the collection: the keys table row at its index (`check_commit` refused an index outside the table).
pub fn machine_key(keys: &KeysCopy, m: &CMachine) -> u32 {
    keys.keys_of(SERVICE_MACHINE, KIND_MACHINE)
        .get(m.index as usize)
        .copied()
        .unwrap_or(0)
}

/// The knob page of machine `m`: the index of its page that is no canvas page, None without one. A machine has one at most.
pub(super) fn knob_page(b: &Collection, m: usize) -> Option<usize> {
    b.pages[..b.np]
        .iter()
        .position(|g| g.owner as usize == m && !g.canvas)
}

/// Lower the collection into `o`: the records of PARAM, MACHINE, PAGE, ACTION and native page kinds. `o` without a buffer only measures. `base` turns callback addresses into image
/// offsets. `voice[m]`: the DSP section has a voice for machine `m` (only then may it render with its own DSP routine). The errors are refusals of the commit.
pub fn lower(
    b: &Collection,
    p: &Profile,
    keys: &KeysCopy,
    voice: &[bool; MAX_M],
    base: u32,
    o: &mut RecordSink,
    plan: &mut Plan,
) -> Result<(), i32> {
    *plan = Plan::new();
    // machine params: file order is machine by machine, then word order
    let mut m = 0;
    while m < b.nm {
        // a machine whose own voice plays leaves the words of the sample number free; any other plays the stock sample they hold
        let places = Places {
            knobs: &p.slots[..p.nslots as usize],
            level_knob: p.level_place,
            words: if voice[m] { p.words } else { &[] },
        };
        let mut count = 0;
        for q in &b.params[..b.nparam] {
            count += usize::from(b.pages[q.page as usize].owner as usize == m);
        }
        let mut word = 0usize;
        // the words a voice and a page read are numbered by parameter, so those a device may leave out come last
        let mut optional = false;
        let mut i = 0;
        while i < b.nparam {
            let q = &b.params[i];
            if b.pages[q.page as usize].owner as usize == m {
                if optional && !q.optional {
                    return Err(E_FORMAT);
                }
                optional = q.optional;
                // more words than the device has places (`param_slots` and `native_words` of its device file)
                let place = places.of(count, word, q.optional);
                if word >= KNOBS || (place.is_none() && !q.optional) {
                    return Err(E_PARAM_FULL);
                }
                let Some(place) = place else {
                    // left out on this device: no row, no knob, no bind
                    word += 1;
                    i += 1;
                    continue;
                };
                plan.file[i] = plan.nfile as u8;
                plan.of_file[plan.nfile] = i as u8;
                plan.nfile += 1;
                (plan.vpos[i], plan.native[i]) = match place {
                    Place::Knob(k) => (k, 0),
                    Place::Word(w) => (NO_KNOB, w),
                };
                plan.pos[i] = if on_tune_slot(q, p) {
                    plan.native[i] = 0;
                    p.tune_slot as u8
                } else {
                    plan.vpos[i]
                };
                plan.word[i] = word as u8;
                plan.machine[i] = m as u8;
                word += 1;
            }
            i += 1;
        }
        m += 1;
    }
    // PARAM
    let mut k = 0;
    while k < plan.nfile {
        let i = plan.of_file[k] as usize;
        let q = &b.params[i];
        // a parameter on the tune slot is the stock TUNE row: its range and template are the row's
        let tune = on_tune_slot(q, p);
        let row = feel_role(q, p);
        let (gmin, gmax) = match row_range(row) {
            Some(r) => r,
            None => return Err(E_FORMAT),
        };
        if !tune && (q.min < gmin * 256 || q.max > gmax * 256) {
            return Err(E_FORMAT); // the range does not fit the row template
        }
        let (qmin, qmax) = if tune {
            (gmin * 256, gmax * 256)
        } else {
            (q.min, q.max)
        };
        // the stock row it copies for storage: a slot stores like an encoder
        let tpl = p.tpl[if row == ROW_SLOT { ROW_ENCODER } else { row } as usize];
        o.head(SERVICE_PARAM, KIND_PARAM_V2, LEN_PARAM_V2 as usize);
        o.p32(k as u32);
        o.p32(tpl);
        o.p32(match plan.native[i] {
            0 => p.slot_base + plan.pos[i] as u32,
            word => NativeSlot {
                unit: plan.machine[i],
                word,
            }
            .encode(),
        });
        o.p32(qmin as u32);
        o.p32(qmax as u32);
        o.p32(q.def.clamp(qmin, qmax) as u32);
        o.text(&q.name, 32);
        o.text(&q.short, 16);
        o.p32(row);
        k += 1;
    }
    // MACHINE, then the knob page of each (page devices)
    let mut m = 0;
    while m < b.nm {
        let mc = &b.machines[m];
        let mut knobs = [0u32; KNOBS];
        if !p.pages {
            if p.tune_code != 0 && (p.tune_slot as usize) < KNOBS {
                knobs[p.tune_slot as usize] = p.tune_code;
            }
            if p.level_code != 0 && (p.level_knob as usize) < KNOBS {
                knobs[p.level_knob as usize] = p.level_code;
            }
            let mut i = 0;
            while i < b.nparam {
                if plan.file[i] != u8::MAX && plan.machine[i] as usize == m && plan.native[i] == 0 {
                    knobs[plan.pos[i] as usize] = KNOB_PARAM | plan.file[i] as u32;
                }
                i += 1;
            }
        }
        o.head(SERVICE_MACHINE, KIND_MACHINE, LEN_MACHINE as usize);
        o.p32(machine_key(keys, mc));
        o.p32(p.clone_of);
        o.p32(POS_END);
        o.p32((p.own_dsp && voice[m]) as u32);
        o.p32(p.level);
        let mut j = 0;
        while j < KNOBS {
            o.p32(knobs[j]);
            j += 1;
        }
        o.text(&mc.name, TEXT);
        o.text(&mc.short, TEXT);
        m += 1;
    }
    if p.pages {
        let mut m = 0;
        while m < b.nm {
            let kp = knob_page(b, m);
            let mut knobs = [0u32; KNOBS];
            let mut i = 0;
            while i < b.nparam {
                if plan.file[i] != u8::MAX && plan.machine[i] as usize == m && plan.native[i] == 0 {
                    knobs[plan.pos[i] as usize] = KNOB_PARAM | plan.file[i] as u32;
                }
                i += 1;
            }
            let mc = &b.machines[m];
            // the page's own name and short name; a machine without a knob page gets its name in capitals as both
            let mut upper = [0u8; TEXT];
            let (name, tab): (&[u8], &[u8]) = match kp {
                Some(g) => (&b.pages[g].name, &b.pages[g].short),
                None => {
                    let n = len_of(&mc.name);
                    let mut j = 0;
                    while j < n {
                        upper[j] = mc.name[j].to_ascii_uppercase();
                        j += 1;
                    }
                    (&mc.name, &upper)
                }
            };
            o.head(SERVICE_PAGE, KIND_PAGE, LEN_PAGE as usize);
            o.p32(machine_key(keys, mc));
            let mut j = 0;
            while j < KNOBS {
                o.p32(knobs[j]);
                j += 1;
            }
            o.p32(p.level);
            o.text(tab, TEXT);
            o.text(name, TEXT);
            m += 1;
        }
    }
    // ACTION
    let mut i = 0;
    while i < b.nparam {
        let q = &b.params[i];
        if q.click != 0 && plan.file[i] != u8::MAX {
            o.head(SERVICE_ACTION, KIND_ACTION, LEN_ACTION as usize);
            o.p32(plan.file[i] as u32);
            o.p32(q.click.wrapping_sub(base));
        }
        i += 1;
    }
    // native pages
    let mut m = 0;
    while m < b.nm {
        let mut canvas = [0usize; MAX_PG];
        let mut n = 0;
        let mut i = 0;
        while i < b.np {
            let g = &b.pages[i];
            if g.owner as usize == m && g.canvas {
                canvas[n] = i;
                n += 1;
            }
            i += 1;
        }
        let v1 = n == 1 && b.pages[canvas[0]].flags == 0;
        let mut taken = 0u32;
        let mut j = 0;
        while j < n {
            let g = &b.pages[canvas[j]];
            let index = canvas_page_slot(g.flags, v1, taken);
            taken |= 1 << index;
            if v1 {
                o.head(
                    SERVICE_NATIVE_PAGE,
                    KIND_NATIVE_PAGE,
                    LEN_NATIVE_PAGE as usize,
                );
                o.p32(1);
            } else {
                o.head(
                    SERVICE_NATIVE_PAGE_V2,
                    KIND_NATIVE_PAGE_V2,
                    LEN_NATIVE_PAGE_V2 as usize,
                );
                o.p32(2);
            }
            o.p32(machine_key(keys, &b.machines[m]));
            o.p32(g.draw.wrapping_sub(base));
            o.p32(g.input.wrapping_sub(base));
            o.text(&g.name, TEXT);
            if !v1 {
                o.p32(index);
                o.p32(g.flags);
            } else {
                // v1 has the binding table at byte 40 of the body: the title ends there
            }
            let mut bi = 0;
            while bi < 8 {
                if bi < g.nbind as usize {
                    let [kind, value, slot] = g.binds[bi];
                    let (kind, v, slot) = if kind == 1 {
                        let i = value as usize;
                        match b.params[..b.nparam].get(i) {
                            Some(_) if plan.file[i] != u8::MAX => (kind, plan.file[i] as u32, slot),
                            // the bind of a parameter the device leaves out: an empty place
                            Some(q) if q.optional => (0, 0, 0),
                            _ => return Err(E_FORMAT),
                        }
                    } else {
                        (kind, value, slot)
                    };
                    o.p32(kind);
                    o.p32(v);
                    o.p32(slot);
                } else {
                    o.p32(0);
                    o.p32(0);
                    o.p32(0);
                }
                bi += 1;
            }
            j += 1;
        }
        m += 1;
    }
    Ok(())
}
