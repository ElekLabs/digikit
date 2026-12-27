//! The effects a module declares and their commit over a `FakeCore`: the collection, the lowering to the effect records of the `register` section (and the effects' lines of
//! `tests/fixtures/records/lowered.golden`, recorded from the builder calls these tables replaced) and the passes of `Records::commit`. Each test makes its own owner or
//! collection: it is not shared.
mod claimed;
mod declared;
use claimed::claim_row;
use core::mem::{align_of, size_of};
use declared::Module;
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::Records;
use dkrt_abi::service::{commit_phase, ModuleCommitCtx, RecordSink};
use dkrt_sdk::*;
use dkrt_svc_fx::declared::*;
use dkrt_svc_fx::fx::Fx;
use dkrt_svc_fx::image::{KIND_EFFECT, LEN_EFFECT, SERVICE_EFFECT};
use dkrt_test_support::contract::locked;
use dkrt_test_support::{load_scratch, FakeCore};
use std::boxed::Box;
use std::sync::MutexGuard;
use std::vec::Vec;

const FXID: u32 = 0x1234;
const DK_PERCENT: u32 = 1;
const DK_BIPOLAR: u32 = 2;

fn keys(fk: &[u32]) -> KeysCopy {
    let mut k = KeysCopy::empty();
    for id in fk {
        k.add_key(SERVICE_EFFECT, KIND_EFFECT, *id).unwrap();
    }
    k
}

/// `OpenCollection::begin` over a scratch block with room for every slot of the largest chain, as the loader lends one.
fn begin_slots(b: &mut OpenCollection, rec: usize) {
    let size = CollectionSize::slots();
    // SAFETY: the block is leaked, `size.bytes()` long
    unsafe { b.begin(rec, &size, load_scratch(size.bytes())) }
}

/// The loader's step before `init`: the scratch sized from the keys, lent to `begin`.
fn begin(fx: &mut Fx, core: &FakeCore, rec: usize, k: &KeysCopy) {
    let bytes = Records::scratch_bytes(fx, core, k);
    Records::begin(fx, core, rec, k, load_scratch(bytes));
}

fn rd(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// An open collection over every slot of a chain, filled from the entries of `module`.
fn declared(module: &Module) -> Box<OpenCollection> {
    let core = FakeCore::new();
    let mut counts = module.0.counts();
    let mut b = Box::new(OpenCollection::new());
    let size = CollectionSize {
        fxs: usize::from(counts.effects),
        params: CollectionSize::slots().params,
    };
    // SAFETY: the block is leaked, `size.bytes()` long
    unsafe { b.begin(0, &size, load_scratch(size.bytes())) };
    counts.machines = 0;
    core.declared.borrow_mut().insert(1, module.0.clone());
    b.collection_mut()
        .declare(&core, 1, counts)
        .expect("collected");
    b
}

/// Effect `name` with a bipolar knob, on both routes and the send first.
fn shifter(d: &mut Module, mix: Option<u32>) {
    let fx = d.effect("Freq shift", "FSH");
    d.routes(fx, ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND);
    d.knob(fx, "Freq Shift", "SHIFT", DK_BIPOLAR, [-64.0, 63.0, 0.0]);
    if let Some(mix) = mix {
        d.mix(fx, mix);
    }
}

/// A module of two effects, the second the shifter.
fn second_of_two(mix: Option<u32>) -> Box<OpenCollection> {
    let mut d = Module::new();
    d.effect("Other", "OTH");
    shifter(&mut d, mix);
    declared(&d)
}

/// The effect records `lower` writes (header words not written) and how many.
fn lowered(b: &Collection, k: &KeysCopy) -> (Vec<u8>, u32) {
    let mut measured = RecordSink::measure();
    lower(b, k, &mut measured).unwrap();
    let mut buf = std::vec![0u8; measured.at];
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    lower(b, k, &mut out).unwrap();
    assert_eq!(
        (out.at, out.count),
        (measured.at, measured.count),
        "the writing pass has the size and count the measuring pass found"
    );
    (buf, out.count)
}

#[test]
fn every_effect_of_a_chain_with_a_full_page_fits() {
    let mut d = Module::new();
    for _ in 0..dkrt_abi::dsp::MAX_FX {
        let fx = d.effect("A", "A");
        for _ in 0..FX_KNOBS {
            d.knob(fx, "K", "K", DK_PERCENT, [0.0, 1.0, 0.5]);
        }
    }
    let b = declared(&d);
    assert_eq!(
        (b.collection().nf, b.collection().nparam),
        (dkrt_abi::dsp::MAX_FX, dkrt_abi::dsp::MAX_FX * FX_KNOBS)
    );
}

#[test]
fn an_effect_lowers_to_an_effect_record_in_keys_order() {
    let b = second_of_two(None);
    let f = b.collection();
    let (buf, count) = lowered(f, &keys(&[0x77, FXID]));
    assert_eq!((count, buf.len()), (2, 16 + 2 * 0x1a4));
    let e = 16 + 0x1a4;
    assert_eq!(
        (
            (rd(&buf, e), rd(&buf, e + 4)),
            rd(&buf, e + 8),
            rd(&buf, e + 12),
            rd(&buf, e + 16),
            rd(&buf, e + 20)
        ),
        (
            (SERVICE_EFFECT, KIND_EFFECT << 16 | LEN_EFFECT),
            1,
            127,
            1,
            FXID
        )
    );
    assert_eq!(&buf[e + 24..e + 27], b"FSH");
    assert_eq!(fx_flags(ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND), 0b101);
    assert_eq!(fx_flags(ROUTE_SEND, ROUTE_SEND), 0b111);
    assert_eq!(f32::from_bits(fx_defaults(f, 1)[0]), 0.0);
    // the display of a bipolar knob is 1
    assert_eq!(rd(&buf, e + 8 + 48 + 4), 1);
}

#[test]
fn the_mix_of_an_entry_sets_the_mix_default_of_the_effect_record_and_127_without_it() {
    let k = keys(&[0x77, FXID]);
    let mix = 16 + 0x1a4 + 12;
    assert_eq!(
        rd(&lowered(second_of_two(None).collection(), &k).0, mix),
        127
    );
    assert_eq!(
        rd(&lowered(second_of_two(Some(64)).collection(), &k).0, mix),
        64
    );
}

#[test]
fn an_effect_without_routes_runs_on_the_master_only_and_one_with_routes_follows_them() {
    let mut d = Module::new();
    d.effect("A", "A");
    let b = d.effect("B", "B");
    d.routes(b, ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND);
    let c = d.effect("D", "D");
    d.routes(c, ROUTE_SEND, ROUTE_SEND);
    let f = declared(&d);
    // no flag bit: master only, default master
    let flags: Vec<u32> = f.collection().fxs[..3]
        .iter()
        .map(|fx| fx_flags(fx.allowed, fx.def))
        .collect();
    assert_eq!(flags, [0, 0b101, 0b111]);
}

// ---- the commit over a FakeCore ------------------------------------------------------------------------------------------------------

const REC: usize = 3;
const FIRST_ROW: u32 = 6;

/// A core whose `dynfx_info` says the effect table starts at row `FIRST_ROW`, with effect row 1 claimed by module record `REC` (the row the effect of ordinal 0 declares to).
fn core() -> (MutexGuard<'static, ()>, FakeCore, Fx) {
    let rows_lock = locked();
    let mut core = FakeCore::new();
    core.set_dynfx(FIRST_ROW, 4);
    let mut fx = Fx::new();
    claim_row(&mut fx, &core, REC, 1);
    (rows_lock, core, fx)
}

/// The commit of module record `rec`, which declares `module`.
fn commit(
    fx: &mut Fx,
    core: &FakeCore,
    rec: usize,
    module: &Module,
    phase: u32,
    k: &KeysCopy,
    sink: &mut RecordSink,
) -> Result<(), i32> {
    core.declared
        .borrow_mut()
        .insert(rec as u8 + 1, module.0.clone());
    let mut ctx = ModuleCommitCtx::new(phase, 0, 0x4000, k, sink);
    ctx.declared = module.0.counts();
    Records::commit(fx, core, rec, &ctx)
}

fn one_shifter() -> Module {
    let mut d = Module::new();
    let fx = d.effect("Freq shift", "FSH");
    d.routes(fx, ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND);
    d.knob(fx, "Freq Shift", "SHIFT", DK_BIPOLAR, [-64.0, 63.0, 0.5]);
    d
}

#[test]
fn the_commit_measures_then_writes_and_declares_the_effects_row() {
    let (_rows, core, mut fx) = core();
    let k = keys(&[FXID]);
    let module = one_shifter();
    begin(&mut fx, &core, REC, &k);
    let mut measured = RecordSink::measure();
    assert_eq!(
        commit(
            &mut fx,
            &core,
            REC,
            &module,
            commit_phase::PREPARE,
            &k,
            &mut measured
        ),
        Ok(())
    );
    assert_eq!((measured.count, measured.at), (1, 16 + LEN_EFFECT as usize));
    let mut buf = std::vec![0u8; measured.at];
    let mut out = RecordSink::over(buf.as_mut_ptr(), buf.len());
    assert_eq!(
        commit(
            &mut fx,
            &core,
            REC,
            &module,
            commit_phase::WRITE,
            &k,
            &mut out
        ),
        Ok(())
    );
    assert_eq!((out.count, out.at, out.rows), (1, measured.at, [0; 3]));
    assert_eq!(
        (rd(&buf, 16), rd(&buf, 20)),
        (SERVICE_EFFECT, KIND_EFFECT << 16 | LEN_EFFECT)
    );
    // nothing of the DSP row is declared before the declare pass (the walker's check comes in between)
    assert_eq!(fx.dsp().flags(1), 0);
    assert_eq!(
        commit(
            &mut fx,
            &core,
            REC,
            &module,
            commit_phase::DECLARE,
            &k,
            &mut out
        ),
        Ok(())
    );
    // the effect's DSP row has the route flags and the knob default the module declares
    assert_eq!(
        (fx.dsp().flags(1), f32::from_bits(fx.dsp().par(1)[0])),
        (0b101, 0.5)
    );
}

#[test]
fn a_module_without_effects_commits_nothing_and_a_provider_adds_none() {
    let core = FakeCore::new();
    let mut fx = Fx::new();
    let k = keys(&[]);
    begin(&mut fx, &core, 1, &k);
    let mut sink = RecordSink::measure();
    assert_eq!(
        commit(
            &mut fx,
            &core,
            1,
            &Module::new(),
            commit_phase::PREPARE,
            &k,
            &mut sink
        ),
        Ok(())
    );
    assert_eq!((sink.count, sink.at), (0, RecordSink::HEADER));
    // a provider that declares an effect
    let mut fx = Fx::new();
    let k = keys(&[FXID]);
    begin(&mut fx, &core, dkrt_abi::PROVIDER_BASE, &k);
    assert_eq!(
        commit(
            &mut fx,
            &core,
            dkrt_abi::PROVIDER_BASE,
            &one_shifter(),
            commit_phase::PREPARE,
            &k,
            &mut RecordSink::measure()
        ),
        Err(E_FORMAT)
    );
}

// ---- golden lowered records -----------------------------------------------------------------------------------------------------

// The effects' lines of `tests/fixtures/records/lowered.golden`: the EFFECT record of each case and what the commit takes from the collection for the effect's DSP row (the route
// flags and the knob defaults). The machines crate has the test for the machines' lines of the same file.

fn hex(b: &[u8]) -> std::string::String {
    b.iter().map(|x| std::format!("{x:02x}")).collect()
}

/// The lines of one case: the records and DSP rows of the effects of `b` from place `from` on.
fn golden_case(name: &str, b: &OpenCollection, k: &KeysCopy, from: usize) -> std::string::String {
    let f = b.collection();
    use std::fmt::Write;
    let mut s = std::string::String::new();
    writeln!(s, "case {name}").unwrap();
    if !f.is_empty() {
        let (buf, _) = lowered(f, k);
        let mut at = 16;
        let mut record = 0;
        while at < buf.len() {
            let kind_len = rd(&buf, at + 4);
            let (kind, len) = (kind_len >> 16, (kind_len & 0xffff) as usize);
            if record >= from {
                writeln!(s, "record {kind} {}", hex(&buf[at..at + len])).unwrap();
            }
            record += 1;
            at += len;
        }
    }
    for i in from..f.nf {
        let d = fx_defaults(f, i);
        writeln!(
            s,
            "fx {} flags {:08x} defaults {}",
            i - from,
            fx_flags(f.fxs[i].allowed, f.fxs[i].def),
            d.iter()
                .map(|w| std::format!("{w:08x}"))
                .collect::<Vec<_>>()
                .join(" ")
        )
        .unwrap();
    }
    s
}

/// `tests/fixtures/modules/commit-demo`: the effect with routes and one knob.
fn commit_demo() -> Box<OpenCollection> {
    let mut d = Module::new();
    let fx = d.effect("Commit FX", "CFX");
    d.routes(fx, ROUTE_SEND | ROUTE_MASTER, ROUTE_SEND);
    d.knob(fx, "Gain", "GAIN", DK_PERCENT, [0.0, 1.27, 0.5]);
    declared(&d)
}

fn golden_text() -> std::string::String {
    let none = OpenCollection::new();
    let mut s = std::string::String::new();
    for case in [
        "dt2-analog",
        "dn2-analog",
        "dn2-shot-canvas-pages",
        "dn2-v1-canvas-page",
        "dn2-sine-knob-page",
    ] {
        s += &golden_case(case, &none, &keys(&[]), 0);
    }
    // the effect of these two cases is the second of the module, as its place in the recorded bytes says
    let fk = keys(&[0x77, FXID]);
    s += &golden_case("dt2-effect", &second_of_two(None), &fk, 1);
    s += &golden_case("dt2-effect-mix-64", &second_of_two(Some(64)), &fk, 1);
    s += &golden_case("dt2-commit-demo", &commit_demo(), &keys(&[FXID]), 0);
    s += &golden_case("dn2-commit-demo", &commit_demo(), &keys(&[FXID]), 0);
    s
}

/// The lines of the golden file that belong to this service: the case headers, the effect records (the record line is the local kind, then the bytes, which begin with
/// the service hash) and the effects' DSP lines.
fn mine(line: &str) -> bool {
    let effect = std::format!("{SERVICE_EFFECT:08x}");
    line.starts_with("case ")
        || line.starts_with("fx ")
        || (line.starts_with("record ")
            && line
                .split(' ')
                .nth(2)
                .is_some_and(|h| h.starts_with(&effect)))
}

#[test]
fn the_lowered_records_of_the_golden_cases_are_the_recorded_bytes() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/records/lowered.golden");
    let text = golden_text();
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let want: Vec<&str> = want.lines().filter(|l| mine(l)).collect();
    let have: Vec<&str> = text.lines().collect();
    if let Some(at) = (0..want.len().max(have.len())).find(|i| want.get(*i) != have.get(*i)) {
        panic!("the lowered records differ from {} at the effects' line {}:\n  now:      {}\n  recorded: {}", path.display(), at + 1, have.get(at).unwrap_or(&"(end)"), want.get(at).unwrap_or(&"(end)"));
    }
}

#[test]
fn the_scratch_is_the_bytes_of_the_effects_the_header_lists() {
    let core = FakeCore::new();
    let fx = Fx::new();
    let ask = |k: &KeysCopy| Records::scratch_bytes(&fx, &core, k);
    assert_eq!(
        ask(&keys(&[])),
        0,
        "a module with no effect needs no collection"
    );
    // an effect and the knobs of its page, each as many as the header lists
    let params_at = (size_of::<CFx>() * 2).div_ceil(align_of::<CParam>()) * align_of::<CParam>();
    let two = params_at + size_of::<CParam>() * 2 * FX_KNOBS;
    assert_eq!(ask(&keys(&[FXID, FXID + 1])), two);
    assert_eq!(CollectionSize::of(&keys(&[FXID, FXID + 1])).bytes(), two);
    // a header that lists as many effects as a chain holds is given every slot of the chain
    let chain: Vec<u32> = (0..dkrt_abi::dsp::MAX_FX as u32).collect();
    assert_eq!(ask(&keys(&chain)), CollectionSize::slots().bytes());
}

#[test]
fn the_collection_is_dropped_when_it_ends_and_its_arrays_are_not_read_again() {
    let mut b = Box::new(OpenCollection::new());
    begin_slots(&mut b, 0);
    assert!(!b.collection().fxs.is_empty());
    b.end();
    assert!(b.collection().fxs.is_empty());
}

#[test]
fn a_knobs_glyph_is_kept_by_effect_index_and_knob_place() {
    let mut d = Module::new();
    d.effect("Other", "OTH");
    let fx = d.effect("Freq shift", "FSH");
    d.knob(fx, "A", "A", DK_PERCENT, [0.0, 1.0, 0.0]);
    let s = d.knob(fx, "S", "S", DK_PERCENT, [0.0, 1.0, 0.0]);
    d.glyph(s, 0x7000);
    let g = declared(&d).collection().glyphs();
    assert_eq!(g[1], [0, 0x7000, 0, 0, 0, 0, 0]);
    assert_eq!(g[0], [0; FX_KNOBS]);
}
