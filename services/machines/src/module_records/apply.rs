//! `Provider::attach` and `Records::apply` of the machines: fill the reserved parameter, action, page and machine rows from the checked records of a module, then register
//! its native pages.

use crate::choices::ChoiceWords;
use crate::controls::click_queue::{ClickAction, ClickQueue};
use crate::controls::knob_turns::{KnobTurns, Options};
use crate::declared::ApplyArgs;
use crate::device::service_device::ServiceDevice;
use crate::module_records::machine_params::has_param;
use crate::module_records::parking::Parking;
use crate::module_records::row_lowering;
use crate::native_page::record;
use crate::native_page::PageTable;
use crate::native_words::{NativeSlot, NativeWords, WORDS};
use crate::registry::Glyphs;
use crate::registry::{copy_text, machine_text, KNOBS, MAX_MACH, MAX_PAGE, MAX_PARAM};
use crate::type_numbers::TypeNumbers;
use crate::voices::Voices;
use dkcontrols::is_choice;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::{iw, rd32};
use dkrt_abi::module_callback::ModuleInstance;
use dkrt_abi::provider::Consumer;
use dkrt_sdk::records::{
    KIND_ACTION, KIND_MACHINE, KIND_PAGE, KIND_PARAM, KIND_PARAM_V2, SERVICE_ACTION,
    SERVICE_MACHINE, SERVICE_PAGE, SERVICE_PARAM,
};
use dkrt_sdk::*;
use dkrt_svc_bitmap::glyph::{KIND_STATES, OFF_KIND};
use dkrt_svc_rows::rows_info::{w, RegState, MACH_TEXT};

/// The owners `fill_rows` publishes into.
pub(crate) struct Owners<'a> {
    pub(crate) reg: &'a mut RegState,
    pub(crate) numbers: &'a TypeNumbers,
    pub(crate) voices: &'a Voices,
    pub(crate) parking: &'a mut Parking,
    pub(crate) clicks: &'a mut ClickQueue,
    pub(crate) glyphs: &'a mut Glyphs,
    pub(crate) steps: &'a mut KnobTurns,
    /// The machine table place of each run-time type the records fill.
    pub(crate) machine_units: &'a mut [u8; MAX_MACH],
}

/// The parameter codes of the records `fill_rows` has written and the native pages seen so far: the state between `attach` and the per-record `apply` of one section (the
/// registry applies one module at a time, in the UI task). It belongs to the owner.
pub struct Applied {
    codes: [u32; MAX_PARAM],
    /// the word of the sound of each parameter that has no knob position
    words: [Option<NativeSlot>; MAX_PARAM],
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
            words: [None; MAX_PARAM],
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
        owners: Owners<'_>,
    ) -> i32 {
        let Owners {
            reg: s,
            numbers,
            voices,
            parking,
            clicks: slots,
            glyphs,
            steps,
            machine_units,
        } = owners;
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
        // the word of the sound of each parameter that is a choice (`choices`)
        let mut choices = [None::<u8>; MAX_PARAM];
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
            let (min, max) = (rd32(b.add(12)), rd32(b.add(16)));
            // the range the turn of the row steps by, and the curve of its role on this device: a device or role without feel data refuses the module (`patchkit gen` refuses it
            // first), before a row is written
            let role = row_lowering::param_role(inf, body);
            if steps
                .set(k, min as i32, max as i32, core.device_id(), role)
                .is_err()
            {
                return E_FORMAT;
            }
            // the table row, with the registry row of core/rows as its second column (published last)
            let lfo = !args.is_some_and(|a| a.no_lfo.get(np) == Some(&true));
            let row = row_lowering::param_row(core, inf, body, (name, short), lfo);
            // the key of a module's parameter is the module and its place in the file
            if let Err(e) =
                s.params
                    .add_at(core, code, owner, (owner as u32) << 16 | np as u32, &row)
            {
                return e;
            }
            // the glyph the module gave the parameter (`glyph` of its entry), over the range of its row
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
            let offered = args.and_then(|a| a.options.get(np)).map_or(0, |o| o.0);
            let states = args
                .and_then(|a| a.glyph.get(np))
                .filter(|&&g| g != 0)
                .is_some_and(|&g| core.rd8(g + OFF_KIND as u32) as u8 == KIND_STATES);
            // word 1 of a row is the parameter's index in the sound
            choices[np] = is_choice(role, offered, states).then_some(row.word(1) as u8);
            codes[np] = code;
            rows[np] = k;
            self.words[np] = NativeSlot::decode(rd32(b.add(8)));
            np += 1;
        }
        // the lists among the module's rows and what depends on them (a list is declared before its dependents)
        if let Some(a) = args {
            for (i, &k) in rows.iter().take(np).enumerate() {
                if let Some(&(offered, retired)) = a.options.get(i).filter(|o| o.0 != 0) {
                    if !steps.set_list(k, Options::new(offered, retired)) {
                        return E_FORMAT;
                    }
                }
                if let Some(&(list, default)) = a.depends.get(i) {
                    if let Some(&at) = rows.get(usize::from(list).wrapping_sub(1)) {
                        steps.set_dependent(k, at, i32::from(default));
                    }
                }
            }
        }
        // the bounds between the module's rows (`above` of a parameter entry): the lower row of each pair carries it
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
            let arg = args.and_then(|a| a.click.get(ai).copied()).unwrap_or(0);
            let action = ClickAction {
                module: ModuleInstance::of(core, owner),
                callback: base + rd32(b.add(4)),
                arg,
            };
            slots.set(rows[rd32(b) as usize], Some(action));
            ai += 1;
        }
        // pages (on a device whose machine pages register before their machine): the machine is published below, so they sit unused until then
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
            let machine = numbers.resolve(core, rd32(b));
            let row = row_lowering::page_row(inf, body, &codes, (name, title), machine);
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
        // the records of a module's machines come in the order of its machine table
        for (unit, body) in consumer.records(SERVICE_MACHINE, KIND_MACHINE).enumerate() {
            let b = body.as_ptr();
            let t = numbers.resolve(core, rd32(b));
            let k = (t - iw(inf, w::M_DYN0)) as usize;
            machine_units[k] = unit as u8;
            let fields = row_lowering::knob_fields(body, 20, knobs, &codes);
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
            // the codes of its parameters on the words of the sound (the load check admits only words the device offers)
            let first = ServiceDevice::native_words(iw(inf, w::DEVICE))
                .first()
                .copied()
                .unwrap_or(0);
            let mut native = [0; WORDS];
            let mut i = 0;
            while i < np {
                if let Some(slot) = self.words[i] {
                    if usize::from(slot.unit) == unit {
                        native[usize::from(slot.word.wrapping_sub(first)) % WORDS] = codes[i];
                    }
                }
                i += 1;
            }
            NativeWords::bound().take(iw(inf, w::M_DYN0), k, u32::from(first), native);
            let mut whole = [0u8; MAX_PARAM];
            let mut n = 0;
            for (i, choice) in choices.iter().take(np).enumerate() {
                if let Some(word) = *choice {
                    if has_param(consumer, rd32(b), Some(unit), &self.words, i) {
                        whole[n] = word;
                        n += 1;
                    }
                }
            }
            ChoiceWords::bound().take(
                ServiceDevice::mirror_rows(iw(inf, w::DEVICE)),
                iw(inf, w::M_DYN0),
                k,
                &whole[..n],
            );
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
        let unit = consumer
            .records(SERVICE_MACHINE, KIND_MACHINE)
            .position(|body| rd32(body.as_ptr()) == machine);
        let mut words = [0u32; 8];
        let mut count = 0;
        for (index, code) in codes[..np].iter().enumerate() {
            if has_param(consumer, machine, unit, &self.words, index) {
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
