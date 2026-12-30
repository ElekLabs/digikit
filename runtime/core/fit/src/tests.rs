extern crate std;

use super::*;
use std::format;
use std::string::String;
use std::vec::Vec;

const MACHINES: u32 = dkheader::name_hash("machines");
const FX: u32 = dkheader::name_hash("fx");

fn pool(owner: u32, name: u32, limit: u32, shape: Shape) -> Pool {
    Pool {
        row: DkrtPool {
            owner,
            name,
            limit,
            used: 0,
            largest: limit,
            limit_kind: 0,
            label: [0; 4],
        },
        shape,
    }
}

fn core_pool(i: usize, limit: u32) -> Pool {
    pool(CORE, core(i), limit, Shape::default())
}

fn n_hash(s: &str) -> u32 {
    dkheader::name_hash(s)
}

/// The pools of a device that has loaded nothing: the six core pools, `machines.types` (a count), `machines.voice_cost` (the largest claim for each of 4 voices) and `fx.cost`
/// (a sum), the last two drawing from the DSP load of 1000.
fn pools() -> Vec<Pool> {
    let dsp = Shape {
        voice: VoiceTerms::NONE,
        scale: 0,
        parent_owner: CORE,
        parent_name: core(CORE_POOL_DSP_COST),
    };
    std::vec![
        core_pool(CORE_POOL_MODULES, 8),
        core_pool(CORE_POOL_SELECTION, 8),
        core_pool(CORE_POOL_ARENA, 524288),
        core_pool(CORE_POOL_STAGE, 131072),
        core_pool(CORE_POOL_DSP_AREA, 524288),
        {
            let mut p = core_pool(CORE_POOL_DSP_COST, 1000);
            p.row.largest = 0;
            p
        },
        {
            let mut p = pool(MACHINES, n_hash("types"), 3, Shape::default());
            p.row.label = *b"MACH";
            p
        },
        {
            // the largest claim so far is 0
            let mut p = pool(
                MACHINES,
                n_hash("voice_cost"),
                u32::MAX,
                Shape { scale: 4, ..dsp },
            );
            p.row.largest = 0;
            p
        },
        pool(FX, n_hash("cost"), u32::MAX, dsp),
    ]
}

fn claim(owner: u32, name: &str, units: u32) -> (u32, u32, u32) {
    (owner, n_hash(name), units)
}

/// Needs with the memory `f` sets and no claims.
fn memory(f: impl FnOnce(&mut Needs)) -> Needs {
    let mut n = Needs::default();
    f(&mut n);
    n
}

fn needs(claims: &[(u32, u32, u32)]) -> Needs {
    let mut n = Needs::default();
    for &(o, p, u) in claims {
        n.claim(o, p, u).unwrap();
    }
    n
}

fn pool_of<'a>(pools: &'a [Pool], owner: u32, name: &str) -> &'a DkrtPool {
    &pools
        .iter()
        .find(|p| p.row.owner == owner && p.row.name == n_hash(name))
        .unwrap()
        .row
}

fn text(b: &[u8]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf8(b[..n].to_vec()).unwrap()
}

fn short_at(p: &[Pool], i: usize, need: u32, room: u32) -> Short {
    short(&p[i], need, room)
}

#[test]
fn the_memory_is_judged_before_the_claims_in_the_loaders_order() {
    let p = pools();
    // nothing fits the staging buffer first, then the arena, the DSP area, and last a claim
    let big = memory(|n| {
        n.file_size = 131073;
        n.arena = 999_999_999;
    });
    assert_eq!(fits_now(&big, &p), Some(short_at(&p, 3, 131073, 131072)));
    let n = memory(|n| n.arena = 524289);
    let s = fits_now(&n, &p).unwrap();
    assert!(s.is_core(CORE_POOL_ARENA) && (s.need, s.free) == (524289, 524288));
    // the DSP range counts the room an alignment can lose: 8 is the granule's own slack
    let n = memory(|n| {
        n.dsp_area = 524288;
        n.dsp_align = 64;
    });
    let s = fits_now(&n, &p).unwrap();
    assert!(s.is_core(CORE_POOL_DSP_AREA) && s.need == 524288 + 56);
    let n = needs(&[claim(MACHINES, "types", 4)]);
    let s = fits_now(&n, &p).unwrap();
    assert_eq!(
        (s.owner, s.name, s.need, s.free),
        (MACHINES, n_hash("types"), 4, 3)
    );
    assert_eq!(s.label, *b"MACH");
    assert!(fits_now(&needs(&[claim(MACHINES, "types", 3)]), &p).is_none());
}

#[test]
fn a_claim_on_a_pool_the_capacity_lacks_is_not_judged() {
    assert!(fits_now(&needs(&[claim(FX, "slots", 99)]), &pools()).is_none());
    assert!(fits_now(&needs(&[claim(FX, "slots", 99)]), &[]).is_none());
}

#[test]
fn a_claim_on_the_rows_of_a_shared_table_is_the_pool_of_that_table() {
    let mut p = pools();
    p.push(pool(
        CORE,
        n_hash("lfo_waves") ^ dkheader::TABLE_ROWS_OWNER,
        2,
        Shape::default(),
    ));
    let mut n = Needs::default();
    n.claim(dkheader::TABLE_ROWS_OWNER, n_hash("lfo_waves"), 3)
        .unwrap();
    let s = fits_now(&n, &p).unwrap();
    assert_eq!((s.owner, s.need, s.free), (CORE, 3, 2));
}

#[test]
fn the_voice_cost_counts_for_every_voice_and_the_effects_add_up() {
    // 250 per voice * 4 voices = 1000: exactly the load; one more is short of the DSP load, which is the pool that runs out
    let p = pools();
    assert!(fits_now(&needs(&[claim(MACHINES, "voice_cost", 250)]), &p).is_none());
    let s = fits_now(&needs(&[claim(MACHINES, "voice_cost", 251)]), &p).unwrap();
    assert!(s.is_core(CORE_POOL_DSP_COST));
    assert_eq!((s.need, s.free), (1004, 1000));
    // 200 per voice is 800; 200 of effects fill it, 201 does not
    let mut p = pools();
    take(&needs(&[claim(MACHINES, "voice_cost", 200)]), &mut p);
    let dsp = p
        .iter()
        .find(|x| x.row.name == core(CORE_POOL_DSP_COST))
        .unwrap()
        .row;
    assert_eq!((dsp.used, dsp.largest), (800, 0));
    assert!(fits_now(&needs(&[claim(FX, "cost", 200)]), &p).is_none());
    assert!(fits_now(&needs(&[claim(FX, "cost", 201)]), &p).is_some());
}

/// Every order of loading five modules (three machines, two effects) ends at the load `check_selection` gives: the largest voice cost for all voices and the effects summed.
#[test]
fn the_pool_rule_and_the_pure_selection_rule_agree_for_any_order_of_the_modules() {
    let machines = [90u32, 240, 10];
    let fx = [25u32, 15];
    let want = check_selection(4, 1000, VoiceTerms::NONE, &machines, &fx);
    for a in 0..5 {
        for b in 0..5 {
            if a == b {
                continue;
            }
            let mut order: Vec<usize> = std::vec![a, b];
            order.extend((0..5).filter(|i| *i != a && *i != b));
            let mut p = pools();
            for i in order {
                let n = if i < 3 {
                    needs(&[claim(MACHINES, "voice_cost", machines[i])])
                } else {
                    needs(&[claim(FX, "cost", fx[i - 3])])
                };
                assert!(fits_now(&n, &p).is_none(), "{i}");
                take(&n, &mut p);
            }
            let dsp = p
                .iter()
                .find(|x| x.row.name == core(CORE_POOL_DSP_COST))
                .unwrap()
                .row;
            assert_eq!(dsp.used, want.own, "{a} {b}");
            assert_eq!(pool_of(&p, MACHINES, "voice_cost").largest, 240);
        }
    }
}

#[test]
fn a_set_loads_its_modules_in_turn() {
    let mut p = pools();
    let n = needs(&[claim(MACHINES, "types", 2)]);
    let set = [n, n, n];
    // 3 rows: the second is the first that does not fit
    let (i, s) = fits_set(&set, &mut p).unwrap();
    assert_eq!((i, s.need, s.free), (1, 2, 1));
    assert_eq!(
        pool_of(&p, MACHINES, "types").used,
        2,
        "a module that does not fit is not taken"
    );
}

#[test]
fn empty_is_the_pools_of_a_runtime_that_has_loaded_nothing_for_the_modules_of_a_set() {
    let mut p = pools();
    let n = needs(&[
        claim(MACHINES, "types", 3),
        claim(MACHINES, "voice_cost", 100),
    ]);
    take(&n, &mut p);
    assert!(fits_now(&needs(&[claim(MACHINES, "types", 1)]), &p).is_some());
    // the loaded modules' claims are forgotten, and with them what they added to the DSP load
    empty(&mut p);
    empty_claimed(&mut p, &n);
    assert!(fits_now(&needs(&[claim(MACHINES, "types", 3)]), &p).is_none());
    let dsp = p
        .iter()
        .find(|x| x.row.name == core(CORE_POOL_DSP_COST))
        .unwrap()
        .row;
    assert_eq!((dsp.used, dsp.largest), (0, 0));
    let arena = p
        .iter()
        .find(|x| x.row.name == core(CORE_POOL_ARENA))
        .unwrap()
        .row;
    assert_eq!((arena.used, arena.largest), (0, 524288 - ARENA_HDR));
    let area = p
        .iter()
        .find(|x| x.row.name == core(CORE_POOL_DSP_AREA))
        .unwrap()
        .row;
    assert_eq!(area.largest, 524288 - dkheader::DSP_SLACK);
}

#[test]
fn take_leaves_the_pools_it_says() {
    let mut p = pools();
    let n = memory(|n| {
        *n = needs(&[claim(MACHINES, "types", 1)]);
        n.arena = 100;
        n.arena_xfer = 40;
        n.dsp_area = 1000;
        n.dsp_align = 8;
    });
    take(&n, &mut p);
    let at = |i: usize| p.iter().find(|x| x.row.name == core(i)).unwrap().row;
    assert_eq!(
        (at(CORE_POOL_ARENA).used, at(CORE_POOL_ARENA).largest),
        (140, 524288 - 140)
    );
    assert_eq!(at(CORE_POOL_DSP_AREA).used, 1000);
    assert_eq!(
        (at(CORE_POOL_MODULES).used, at(CORE_POOL_SELECTION).used),
        (1, 1)
    );
    assert_eq!(pool_of(&p, MACHINES, "types").used, 1);
}

fn line(p: &[Pool]) -> String {
    let mut b = [0u8; LINE_MAX];
    let n = load_line(p, &mut b);
    text(&b[..n])
}

#[test]
fn the_load_line_is_the_dsp_and_cpu_memory_of_the_pools_with_the_ticked_modules_taken() {
    let mut p = pools();
    empty(&mut p);
    assert_eq!(line(&p), "DSP 0% CPU 0%");
    take(
        &memory(|n| {
            n.arena = 32;
            n.arena_xfer = 1392;
            n.dsp_area = 265600;
            n.dsp_align = 64;
        }),
        &mut p,
    );
    // 265656 of 524288 is 51%, 1424 of 524288 rounds up to 1%
    assert_eq!(line(&p), "DSP 51% CPU 1%");
    // a pool the capacity lacks or that has no limit is left out
    assert_eq!(line(&p[..2]), "");
    p[2].row.limit = 0;
    assert_eq!(line(&p), "DSP 51%");
}

#[test]
fn the_voice_rule_takes_the_largest_machine_for_every_voice() {
    // headroom 1000, 4 voices: 250 per voice at most
    let c = check_selection(4, 1000, VoiceTerms::NONE, &[100, 250, 60], &[]);
    assert_eq!((c.own, c.headroom, c.fits), (1000, 1000, true));
    let c = check_selection(4, 1000, VoiceTerms::NONE, &[100, 251], &[]);
    assert_eq!((c.own, c.fits), (1004, false));
}

#[test]
fn a_full_selection_adds_the_effects_to_the_voices() {
    // 200 per voice * 4 voices = 800, and 200 for two effects: exactly full
    assert!(check_selection(4, 1000, VoiceTerms::NONE, &[200, 150], &[120, 80]).fits);
    // one instruction more in an effect, and it does not
    let c = check_selection(4, 1000, VoiceTerms::NONE, &[200, 150], &[120, 81]);
    assert_eq!((c.own, c.fits), (1001, false));
}

#[test]
fn a_selection_of_effects_only_is_the_sum_of_the_effects() {
    assert_eq!(
        check_selection(16, 500, VoiceTerms::NONE, &[], &[300, 200]).own,
        500
    );
    assert!(check_selection(16, 500, VoiceTerms::NONE, &[], &[300, 200]).fits);
    assert!(!check_selection(16, 500, VoiceTerms::NONE, &[], &[300, 201]).fits);
    // nothing selected: nothing to fit
    assert!(check_selection(16, 0, VoiceTerms::NONE, &[], &[]).fits);
}

#[test]
fn the_texts_name_a_core_pool_by_what_a_person_calls_it_and_any_other_by_its_label() {
    let p = pools();
    let mut b = [0u8; 40];
    let s = Short {
        need: 400 * 1024,
        free: 254 * 1024 + 5,
        ..short_at(&p, 4, 0, 0)
    };
    short_text(&mut b, &s, false);
    assert_eq!(text(&b), "DSP 400K > 254K FREE");
    short_text(&mut b, &s, true);
    assert_eq!(text(&b), "DSP 400K>254K");
    let s = Short {
        need: 70_000,
        free: 65_536,
        ..short_at(&p, 3, 0, 0)
    };
    short_text(&mut b, &s, false);
    assert_eq!(text(&b), "FILE 69K > 64K MAX");
    let s = short_at(&p, 6, 5, 2);
    short_text(&mut b, &s, false);
    assert_eq!(text(&b), "MACH 5 > 2 FREE");
    // no label: a generic word, never a hash
    let mut s = short_at(&p, 6, 5, 2);
    s.label = [0; 4];
    short_text(&mut b, &s, true);
    assert_eq!(text(&b), "POOL 5>2");
    assert_eq!(format!("{}", text(&b)).len(), 8);
}
