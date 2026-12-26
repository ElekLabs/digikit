//! `Provider::attach` and `Records::apply` of the machines: fill the reserved parameter, action, page and machine rows from the checked records of a module, then register
//! its native pages.

use crate::build::ApplyArgs;
use crate::controls::click_queue::ClickQueue;
use crate::controls::knob_turns::KnobTurns;
use crate::module_records::parking::Parking;
use crate::module_records::record_rules::PARAM_ROLE_AT;
use crate::native_page::record;
use crate::native_page::PageTable;
use crate::registry::Glyphs;
use crate::registry::{copy_text, machine_text, KNOBS, KNOB_PARAM, MAX_PAGE, MAX_PARAM};
use crate::type_numbers::TypeNumbers;
use crate::voices::Voices;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::{iw, rd32};
use dkrt_abi::provider::Consumer;
use dkrt_sdk::records::{
    KIND_ACTION, KIND_MACHINE, KIND_PAGE, KIND_PARAM, KIND_PARAM_V2, SERVICE_ACTION,
    SERVICE_MACHINE, SERVICE_PAGE, SERVICE_PARAM,
};
use dkrt_sdk::*;
use dkrt_svc_rows::rows_info::{w, RegState, MACH_TEXT};

/// The word of a table row (+0x24) the stock LFO destination list tests (finding 237): a knob is offered when its bits cover the mask of the LFO. The default glyph's template
/// (DT2) and the on/off template (DN2) hold 0, so a machine knob copying them is never offered. Every knob of a machine is a destination: the row takes the word of the device's
/// fader template (what stock gives a continuous knob: 0x1e00 on the DT2 and DN2, 0xe00 on the Syntakt, which has two LFOs). Only machine rows pass here; effect and send rows keep
/// the word of their own template. A parameter that says no (`DK_PARAM_NO_LFO`, `allowed` false) holds 0: no LFO's mask is covered.
unsafe fn lfo_destination<C: CoreApi>(
    core: &C,
    inf: *const u32,
    row: &mut dkrt_svc_rows::ParamRow,
    allowed: bool,
) {
    const DEST_WORD: usize = 9;
    const FADER: usize = 1;
    let size = iw(inf, w::PF_SIZE);
    if (size / 4) as usize <= DEST_WORD {
        return;
    }
    let fader = iw(inf, w::P_TABLE) + iw(inf, w::P_TPL + FADER) * size;
    let word = if allowed {
        core.rd(fader + 4 * DEST_WORD as u32)
    } else {
        0
    };
    row.set(DEST_WORD, word);
}

/// The parameter codes of the records `fill_rows` has written and the native pages seen so far: the state between `attach` and the per-record `apply` of one section (the
/// registry applies one module at a time, in the UI task). It belongs to the owner.
pub struct Applied {
    codes: [u32; MAX_PARAM],
    np: usize,
    ni: usize,
}

impl Default for Applied {
    fn default() -> Applied {
        Applied::new()
    }
}

impl Applied {
    pub const fn new() -> Applied {
        Applied {
            codes: [0; MAX_PARAM],
            np: 0,
            ni: 0,
        }
    }

    /// The parameter codes written for the last section, and how many.
    pub fn codes(&self) -> &[u32] {
        &self.codes[..self.np]
    }

    /// How many native page records the last section's walk has applied.
    pub fn native_seen(&self) -> usize {
        self.ni
    }
}

impl Applied {
    /// Fill the reserved parameter, action, page and machine rows from the (checked) records. `inf` is the words of `rows_info`, `args` the callback arguments and glyphs of the
    /// last commit (`glyphs` is the table they are entered in).
    pub(crate) unsafe fn fill_rows<C: CoreApi>(
        &mut self,
        core: &C,
        consumer: &Consumer<'_>,
        inf: *const u32,
        args: Option<&ApplyArgs>,
        s: &mut RegState,
        numbers: &TypeNumbers,
        voices: &Voices,
        parking: &mut Parking,
        slots: &mut ClickQueue,
        glyphs: &mut Glyphs,
        steps: &mut KnobTurns,
    ) -> i32 {
        let (owner, base) = (consumer.id().get(), consumer.base());
        // a machine whose key has no run-time type number (none assigned, or one outside the range) is refused before any row is written, as `ck_rows` does at load: the rows are
        // indexed by the number
        let mut refused = OK;
        for body in consumer.records(SERVICE_MACHINE, KIND_MACHINE) {
            let b = body.as_ptr();
            if refused == OK {
                let t = numbers.resolve(core, rd32(b));
                refused = capacity::machine_type(
                    t,
                    iw(inf, w::M_DYN0),
                    iw(inf, w::M_DYN_N),
                    rd32(b.add(4)),
                    iw(inf, w::M_FIRST),
                );
            }
        }
        if refused != OK {
            return refused;
        }
        // parameters first: their codes are what the machines' knobs name
        let mut codes = [0u32; MAX_PARAM];
        let mut rows = [0usize; MAX_PARAM]; // the file's parameter i sits in row rows[i]
        let mut np = 0usize;
        for body in consumer
            .records(SERVICE_PARAM, KIND_PARAM)
            .chain(consumer.records(SERVICE_PARAM, KIND_PARAM_V2))
        {
            let b = body.as_ptr();
            // the first free row of the table: the strings of the row are the service's buffers of that place, so the place is chosen before the row is written
            let first = s.params.first();
            let mut k = 0;
            while k < MAX_PARAM && s.params.consumer(core, first + k as u32) != 0 {
                k += 1;
            }
            if k == MAX_PARAM {
                continue; // cannot happen after `check`
            }
            let code = first + k as u32;
            copy_text(s.s.param_name[k].as_mut_ptr(), b.add(24), 32);
            copy_text(s.s.param_short[k].as_mut_ptr(), b.add(56), 16);
            let (name, short) = (
                DevAddr::of_ptr(s.s.param_name[k].as_ptr()).get(),
                DevAddr::of_ptr(s.s.param_short[k].as_ptr()).get(),
            );
            let (tpl, slot, min, max, def) = (
                rd32(b.add(4)),
                rd32(b.add(8)),
                rd32(b.add(12)),
                rd32(b.add(16)),
                rd32(b.add(20)),
            );
            // the role whose feel the turn follows: stored in the record (`KIND_PARAM_V2`); a record written before it names none, and its role is the first role that copies the stock row
            let mut role = 0u32;
            if body.len() > PARAM_ROLE_AT {
                role = rd32(b.add(PARAM_ROLE_AT));
            } else {
                let mut i = 6u32;
                while i > 0 {
                    i -= 1;
                    if iw(inf, w::P_TPL + i as usize) == tpl {
                        role = i;
                    }
                }
            }
            // the range the turn of the row steps by, and the curve of its role on this device: a device or role without feel data refuses the module (`patchkit gen` refuses it
            // first), before a row is written
            if steps
                .set(k, min as i32, max as i32, core.device_id(), role)
                .is_err()
            {
                return E_FORMAT;
            }
            // the table row, with the registry row of core/rows as its second column (published last)
            let mut row =
                dkrt_svc_rows::lower_param_row(core, inf, tpl, slot, min, max, def, name, short);
            let allowed = !args.is_some_and(|a| a.no_lfo.get(np) == Some(&true));
            lfo_destination(core, inf, &mut row, allowed);
            // the key of a module's parameter is the module and its place in the file
            if let Err(e) =
                s.params
                    .add_at(core, code, owner, (owner as u32) << 16 | np as u32, &row)
            {
                return e;
            }
            // the glyph the module gave the parameter (`dk_machine_param_set_glyph`), over the range of its row
            if let Some(a) = args {
                if np < a.glyph.len() && a.glyph[np] != 0 {
                    glyphs.set(
                        code,
                        a.glyph[np],
                        rd32(b.add(12)) as i32,
                        rd32(b.add(16)) as i32,
                    );
                }
            }
            codes[np] = code;
            rows[np] = k;
            np += 1;
        }
        // the bounds between the module's rows (`dk_machine_param_set_bound`): the lower row of each pair carries it
        if let Some(a) = args {
            let mut i = 0;
            while i < np {
                let (upper, gap) = a.bound[i];
                if upper != 0 {
                    steps.set_bound(rows[i], rows[upper as usize - 1], gap);
                }
                i += 1;
            }
        }
        // click actions: the callback's address is the module's load address plus its image offset
        let mut ai = 0usize;
        for body in consumer.records(SERVICE_ACTION, KIND_ACTION) {
            let b = body.as_ptr();
            slots.set(rows[rd32(b) as usize], base + rd32(b.add(4)));
            if let Some(&arg) = args.and_then(|a| a.click.get(ai)) {
                slots.set_arg(rows[rd32(b) as usize], arg);
            }
            ai += 1;
        }
        // pages (on a device whose machine pages register before their machine): the machine is published below, so they sit unused until then
        let slot_base = iw(inf, w::SLOT_BASE);
        for body in consumer.records(SERVICE_PAGE, KIND_PAGE) {
            let b = body.as_ptr();
            // the first free row of the table: the strings of the row are the service's buffers of that place, so the place is chosen before the row is written
            let first = s.pages.first();
            let mut k = 0;
            while k < MAX_PAGE && s.pages.consumer(core, first + k as u32) != 0 {
                k += 1;
            }
            if k == MAX_PAGE {
                continue; // cannot happen after `check`
            }
            copy_text(s.s.page_name[k].as_mut_ptr(), b.add(40), MACH_TEXT);
            copy_text(
                s.s.page_title[k].as_mut_ptr(),
                b.add(40 + MACH_TEXT),
                MACH_TEXT,
            );
            let name = dkrt_svc_rows::make_rep(
                s.s.rep_pname[k].as_mut_ptr(),
                s.s.page_name[k].as_ptr(),
                false,
            );
            let title = dkrt_svc_rows::make_rep(
                s.s.rep_ptitle[k].as_mut_ptr(),
                s.s.page_title[k].as_ptr(),
                false,
            );
            let mut row = dkrt_svc_rows::PageRow::zeroed(iw(inf, w::PG_ROW_SIZE) as usize);
            let (c0, s0) = (iw(inf, w::PGO_C) as usize, iw(inf, w::PGO_S) as usize);
            let mut j = 0;
            while j < KNOBS {
                let kn = rd32(b.add(4 + 4 * j));
                let known = kn & KNOB_PARAM != 0;
                row.set_at(
                    c0 + 4 * j,
                    &(if known {
                        codes[(kn & !KNOB_PARAM) as usize]
                    } else {
                        0
                    })
                    .to_be_bytes(),
                );
                row.set_at(
                    s0 + 4 * j,
                    &(if known { slot_base + j as u32 } else { 0 }).to_be_bytes(),
                );
                j += 1;
            }
            row.set_at(c0 + 4 * KNOBS, &rd32(b.add(36)).to_be_bytes()); // the level code
            row.set_at(iw(inf, w::PGO_NAME) as usize, &name.to_be_bytes());
            row.set_at(iw(inf, w::PGO_TITLE) as usize, &title.to_be_bytes());
            // the page belongs to its machine from this store on
            row.set_at(
                iw(inf, w::PGO_MACH) as usize,
                &numbers.resolve(core, rd32(b)).to_be_bytes(),
            );
            if let Err(e) = s.pages.add_at(
                core,
                first + k as u32,
                owner,
                (owner as u32) << 16 | k as u32,
                &row,
            ) {
                return e;
            }
        }
        // machines
        let knobs = iw(inf, w::KNOBS) as usize;
        for body in consumer.records(SERVICE_MACHINE, KIND_MACHINE) {
            let b = body.as_ptr();
            let t = numbers.resolve(core, rd32(b));
            let k = (t - iw(inf, w::M_DYN0)) as usize;
            // the machine's knob words: the code of its own parameter, or the stock code or value the record names
            let mut fields = [0u32; KNOBS];
            let mut j = 0;
            while j < knobs && j < KNOBS {
                let kn = rd32(b.add(20 + 4 * j));
                fields[j] = if kn & KNOB_PARAM != 0 {
                    codes[(kn & !KNOB_PARAM) as usize]
                } else {
                    kn
                };
                j += 1;
            }
            // strings
            let (long, short) = machine_text(s, k, b.add(52), b.add(52 + MACH_TEXT), true);
            let (name, sname) = (
                DevAddr::of_ptr(s.s.mach_name[k].as_ptr()).get(),
                DevAddr::of_ptr(s.s.mach_short[k].as_ptr()).get(),
            );
            // the whole row of the machine-type table: the machine row (the name pointer in it marks the row as used) and the firmware's per-type tables (names, permission,
            // byte, page map, reverse maps): the clone's rows, our names and our knobs' parameters. The table writes the columns and publishes the machine row last.
            let n = knobs.min(KNOBS);
            let row = crate::type_numbers::type_tables::lower(
                core,
                inf,
                &s.params,
                &crate::type_numbers::type_tables::Machine {
                    clone: rd32(b.add(4)),
                    pos: rd32(b.add(8)),
                    own: rd32(b.add(12)),
                    long,
                    short,
                    sname,
                    name,
                    fields: &fields[..n],
                    level: rd32(b.add(16)),
                    names: (name, sname),
                    knob_codes: &fields[..n],
                    placeholder: false,
                },
            );
            // the number is the type's own: a row held for it (the placeholder of an absent machine) is taken over with no vacant state between
            if let Err(e) = s.types.add_at(core, t, owner, t, &row) {
                return e;
            }
            voices.publish(core, &s.types);
            parking.row_filled(k);
        }
        // what the native pages need when the walker reaches them in file order
        self.codes = codes;
        self.np = np;
        self.ni = 0;
        OK
    }

    /// A native page record, in file order after every machine row is in: its callbacks are registered. Other kinds: OK.
    pub(crate) unsafe fn native_page<C: CoreApi>(
        &mut self,
        core: &C,
        numbers: &TypeNumbers,
        (kind, b): (u32, *const u8),
        consumer: &Consumer<'_>,
        args: Option<&ApplyArgs>,
        pages: &mut PageTable,
    ) -> i32 {
        if !record::is_kind(kind) {
            return OK;
        }
        let base = consumer.base();
        let (codes, np, ni) = (&self.codes, self.np, self.ni);
        let mut rc = OK;
        // Snapshot only this machine's existing parameters, independently of
        // its page2 encoder bindings. Registry order is declaration order.
        let machine = rd32(b.add(4));
        let mut words = [0u32; 8];
        let mut count = 0;
        for (index, code) in codes[..np].iter().enumerate() {
            let mut owned = false;
            for (service, k, offset) in [
                (SERVICE_MACHINE, KIND_MACHINE, 20),
                (SERVICE_PAGE, KIND_PAGE, 4),
            ] {
                for body in consumer.records(service, k) {
                    let row = body.as_ptr();
                    if rd32(row) == machine {
                        for j in 0..8 {
                            if rd32(row.add(offset + 4 * j)) == (KNOB_PARAM | index as u32) {
                                owned = true;
                            }
                        }
                    }
                }
            }
            if owned {
                if count == words.len() {
                    rc = E_FORMAT;
                    break;
                }
                words[count] = *code;
                count += 1;
            }
        }
        if rc == OK {
            rc = record::apply(
                core,
                numbers,
                pages,
                kind,
                b,
                base,
                codes,
                &words[..count],
                args.and_then(|a| a.native.get(ni).copied()),
                consumer.id().get(),
            );
            if rc == OK {
                // a tune-role word carries its step in the page frame (the page is registered, so it is found)
                if let Some(a) = args {
                    for (index, code) in codes[..np].iter().enumerate() {
                        let step = a.tune.get(index).copied().unwrap_or(0);
                        if step != 0 {
                            pages.set_word_step(*code, step);
                        }
                    }
                }
            }
        }
        self.ni += 1;
        rc
    }
}
