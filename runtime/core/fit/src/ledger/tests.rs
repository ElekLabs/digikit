extern crate std;

use super::*;
use crate::{check_selection, VoiceTerms};
use std::vec::Vec;

fn pkg(n: u8) -> OwnerId {
    OwnerId(n)
}

fn key(owner: Owner, name: u32) -> PoolKey {
    PoolKey { owner, name }
}

const TOKENS: u32 = 1;
const LIMITS: u32 = 2;
const VOICE: u32 = 10;
const FX: u32 = 11;
const DSP: u32 = 12;

fn sum(name: u32, limit: u32) -> ResourceDecl {
    ResourceDecl {
        name,
        limit,
        aggregate: Aggregate::Sum,
        draws_from: None,
        limit_kind: 2,
        label: [0; 4],
    }
}

fn want(pool: PoolKey, units: u32) -> Want {
    Want { pool, units }
}

/// The service package 1 owns `ref.tokens` (limit 2).
fn with_tokens() -> (ResourceLedger, PoolKey) {
    let mut l = ResourceLedger::new();
    l.declare(Owner::Package(pkg(1)), &sum(TOKENS, 2)).unwrap();
    (l, key(Owner::Package(pkg(1)), TOKENS))
}

#[test]
fn claim_over_limit_is_refused_and_claims_nothing() {
    let (mut l, tokens) = with_tokens();
    let other = key(Owner::Core, LIMITS);
    l.declare(Owner::Core, &sum(LIMITS, 1)).unwrap();
    l.claim(pkg(2), &[want(tokens, 1)]).unwrap();
    // the first want would fit, the second does not: neither is taken
    let short = l
        .claim(pkg(3), &[want(tokens, 1), want(other, 2)])
        .unwrap_err();
    assert_eq!(
        short,
        ClaimError::Short(PoolShort {
            pool: other,
            need: 2,
            free: 1,
            holder: None
        })
    );
    assert_eq!(l.fits(&[want(tokens, 1)]), Ok(()));
    assert_eq!(
        l.fits(&[want(tokens, 2)]),
        Err(PoolShort {
            pool: tokens,
            need: 2,
            free: 1,
            holder: Some(pkg(2))
        })
    );
    // a pool nobody declared is short with nothing free
    let ghost = key(Owner::Core, 99);
    assert_eq!(
        l.fits(&[want(ghost, 1)]),
        Err(PoolShort {
            pool: ghost,
            need: 1,
            free: 0,
            holder: None
        })
    );
}

#[test]
fn fits_changes_nothing() {
    let (mut l, tokens) = with_tokens();
    for _ in 0..5 {
        l.fits(&[want(tokens, 2)]).unwrap();
    }
    l.claim(pkg(2), &[want(tokens, 2)]).unwrap();
}

#[test]
fn release_returns_units() {
    let (mut l, tokens) = with_tokens();
    l.claim(pkg(2), &[want(tokens, 2)]).unwrap();
    assert!(l.claim(pkg(3), &[want(tokens, 1)]).is_err());
    l.release(pkg(2));
    l.claim(pkg(3), &[want(tokens, 2)]).unwrap();
    // releasing a package that claimed nothing is harmless
    l.release(pkg(9));
}

#[test]
fn a_consumer_that_claims_again_adds_to_its_claim() {
    let (mut l, tokens) = with_tokens();
    l.claim(pkg(2), &[want(tokens, 1)]).unwrap();
    assert!(l.claim(pkg(2), &[want(tokens, 2)]).is_err());
    l.claim(pkg(2), &[want(tokens, 1)]).unwrap();
    l.release(pkg(2));
    assert_eq!(l.fits(&[want(tokens, 2)]), Ok(()));
}

#[test]
fn withdraw_is_refused_while_claimed() {
    let (mut l, tokens) = with_tokens();
    l.claim(pkg(2), &[want(tokens, 1)]).unwrap();
    assert_eq!(l.withdraw(Owner::Package(pkg(1))), Err(LedgerError::InUse));
    l.release(pkg(2));
    l.withdraw(Owner::Package(pkg(1))).unwrap();
    // the pool is gone, and can be declared again
    assert!(l.fits(&[want(tokens, 1)]).is_err());
    l.declare(Owner::Package(pkg(1)), &sum(TOKENS, 2)).unwrap();
}

#[test]
fn withdraw_is_refused_while_another_pool_draws_from_it() {
    let mut l = ResourceLedger::new();
    l.declare(Owner::Package(pkg(1)), &sum(DSP, 100)).unwrap();
    let child = ResourceDecl {
        draws_from: Some(key(Owner::Package(pkg(1)), DSP)),
        ..sum(FX, 100)
    };
    l.declare(Owner::Package(pkg(2)), &child).unwrap();
    assert_eq!(l.withdraw(Owner::Package(pkg(1))), Err(LedgerError::InUse));
    l.withdraw(Owner::Package(pkg(2))).unwrap();
    l.withdraw(Owner::Package(pkg(1))).unwrap();
}

#[test]
fn duplicate_declare_is_refused() {
    let (mut l, _) = with_tokens();
    assert_eq!(
        l.declare(Owner::Package(pkg(1)), &sum(TOKENS, 9)),
        Err(LedgerError::Duplicate)
    );
    // the same name of another owner is another pool
    l.declare(Owner::Package(pkg(2)), &sum(TOKENS, 9)).unwrap();
    l.declare(Owner::Core, &sum(TOKENS, 9)).unwrap();
    let orphan = ResourceDecl {
        draws_from: Some(key(Owner::Core, 77)),
        ..sum(FX, 1)
    };
    assert_eq!(
        l.declare(Owner::Core, &orphan),
        Err(LedgerError::UnknownParent)
    );
}

#[test]
fn draws_from_counts_against_parent() {
    let mut l = ResourceLedger::new();
    let parent = key(Owner::Core, DSP);
    l.declare(Owner::Core, &sum(DSP, 100)).unwrap();
    let a = key(Owner::Package(pkg(1)), FX);
    let b = key(Owner::Package(pkg(2)), FX);
    for (n, k) in [(1, a), (2, b)] {
        l.declare(
            Owner::Package(pkg(n)),
            &ResourceDecl {
                draws_from: Some(parent),
                ..sum(FX, 1000)
            },
        )
        .unwrap();
        assert_eq!(k.name, FX);
    }
    l.claim(pkg(3), &[want(a, 60)]).unwrap();
    // pool b has room of its own, the parent has 40 left
    assert_eq!(
        l.claim(pkg(4), &[want(b, 41)]),
        Err(ClaimError::Short(PoolShort {
            pool: parent,
            need: 41,
            free: 40,
            holder: None
        }))
    );
    l.claim(pkg(4), &[want(b, 40)]).unwrap();
    // the parent's own claims count with its children's
    assert!(l.claim(pkg(5), &[want(parent, 1)]).is_err());
    l.release(pkg(3));
    l.claim(pkg(5), &[want(parent, 60)]).unwrap();
    let mut rows = [PoolReport {
        pool: parent,
        limit: 0,
        used: 0,
        largest: 0,
        limit_kind: 0,
        label: [0; 4],
    }; 4];
    let n = l.report(&mut rows);
    assert_eq!(n, 3);
    assert_eq!(
        (rows[0].pool, rows[0].limit, rows[0].used, rows[0].largest),
        (parent, 100, 100, 0)
    );
    assert_eq!((rows[1].pool, rows[1].used, rows[1].largest), (a, 0, 1000));
    assert_eq!((rows[2].pool, rows[2].used, rows[2].largest), (b, 40, 960));
}

/// The pools of the voice rule: voices (`Max`, scaled by the voice count) and effects (`Sum`) both draw from the DSP pool.
fn dsp_ledger(voices: u32, headroom: u32, terms: VoiceTerms) -> (ResourceLedger, PoolKey, PoolKey) {
    let mut l = ResourceLedger::new();
    let dsp = key(Owner::Core, DSP);
    l.declare(Owner::Core, &sum(DSP, headroom)).unwrap();
    let draw = Some(dsp);
    l.declare(
        Owner::Package(pkg(1)),
        &ResourceDecl {
            name: VOICE,
            limit: u32::MAX,
            aggregate: Aggregate::Max {
                scale: voices as u16,
                voice: terms,
            },
            draws_from: draw,
            limit_kind: 1,
            label: [0; 4],
        },
    )
    .unwrap();
    l.declare(
        Owner::Package(pkg(2)),
        &ResourceDecl {
            draws_from: draw,
            ..sum(FX, u32::MAX)
        },
    )
    .unwrap();
    (
        l,
        key(Owner::Package(pkg(1)), VOICE),
        key(Owner::Package(pkg(2)), FX),
    )
}

#[test]
fn voice_rule_matches_check_selection_over_a_grid() {
    let machines = [[100u32, 250, 60], [100, 251, 0], [90, 240, 10]];
    let fx = [[0u32, 0], [0, 0], [25, 15]];
    let mut asked = 0;
    // no terms, an adapter only, a replaced voice cheaper and dearer than the machines
    for terms in [
        VoiceTerms::NONE,
        VoiceTerms::new(10, 0),
        VoiceTerms::new(10, 60),
        VoiceTerms::new(10, 300),
    ] {
        for (m, f) in machines.iter().zip(fx.iter()) {
            for (voices, headroom) in [(4u32, 1000u32), (4, 1004), (8, 500), (1, 250)] {
                let (mut l, voice, fxp) = dsp_ledger(voices, headroom, terms);
                let mut fits = true;
                let mut taken = 3;
                for &c in m {
                    taken += 1;
                    fits &= l.claim(pkg(taken), &[want(voice, c)]).is_ok();
                }
                for &c in f {
                    taken += 1;
                    fits &= l.claim(pkg(taken), &[want(fxp, c)]).is_ok();
                }
                let machines: Vec<u32> = m.to_vec();
                let fx: Vec<u32> = f.to_vec();
                assert_eq!(
                    fits,
                    check_selection(voices, headroom, terms, &machines, &fx).fits,
                    "{terms:?} {m:?} {f:?} {voices} voices {headroom}"
                );
                asked += 1;
            }
        }
    }
    assert_eq!(asked, 48);
}

/// The ledger and the fit rule of the menu and the hosts (`crate::fits_now`, over the same pools and shapes) refuse the same module of a set with the same need and free: the
/// DSP load of cases that start from some load (`largest` per-voice cost, the effects as the rest) and load modules of (voice cost, effect cost) in turn.
#[test]
fn the_ledger_and_the_fit_rule_refuse_the_same_module_with_the_same_figures() {
    use crate::{Needs, Pool, Shape};
    // (voices, headroom, largest voice cost loaded, effect cost loaded, modules)
    let cases: [(u32, u32, u32, u32, &[(u32, u32)]); 6] = [
        (4, 1000, 0, 0, &[(250, 0)]),
        (4, 1000, 0, 0, &[(251, 0)]),
        (4, 1000, 0, 0, &[(200, 0), (0, 200)]),
        (4, 1000, 0, 0, &[(200, 0), (0, 201)]),
        (4, 1000, 100, 100, &[(150, 0), (0, 300), (0, 101)]),
        (8, 900, 50, 0, &[(60, 10), (60, 10), (100, 0), (0, 400)]),
    ];
    let terms = [
        VoiceTerms::NONE,
        VoiceTerms::new(10, 0),
        VoiceTerms::new(10, 60),
    ];
    for (n, ((voices, headroom, largest, fx_used, modules), terms)) in cases
        .into_iter()
        .flat_map(|c| terms.map(|t| (c, t)))
        .enumerate()
    {
        let (mut l, voice, fxp) = dsp_ledger(voices, headroom, terms);
        l.claim(pkg(3), &[want(voice, largest)]).unwrap();
        l.claim(pkg(4), &[want(fxp, fx_used)]).unwrap();
        let dsp = Shape {
            voice: VoiceTerms::NONE,
            scale: 0,
            parent_owner: 1,
            parent_name: DSP,
        };
        let pool =
            |owner: u32, name: u32, limit: u32, used: u32, largest: u32, shape: Shape| Pool {
                row: dkrt_sdk::DkrtPool {
                    owner,
                    name,
                    limit,
                    used,
                    largest,
                    limit_kind: 0,
                    label: [0; 4],
                },
                shape,
            };
        let mut pools = std::vec![
            pool(
                1,
                DSP,
                headroom,
                terms.load(voices, largest) + fx_used,
                largest,
                Shape::default()
            ),
            pool(
                2,
                VOICE,
                u32::MAX,
                terms.load(voices, largest),
                largest,
                Shape {
                    voice: terms,
                    scale: voices,
                    ..dsp
                }
            ),
            pool(3, FX, u32::MAX, fx_used, 0, dsp),
        ];
        let mut ledger_short = None;
        let mut fit_short = None;
        for (i, &(vc, fc)) in modules.iter().enumerate() {
            let mut wants = Vec::new();
            let mut need = Needs::default();
            if vc > 0 {
                wants.push(want(voice, vc));
                need.claim(2, VOICE, vc).unwrap();
            }
            if fc > 0 {
                wants.push(want(fxp, fc));
                need.claim(3, FX, fc).unwrap();
            }
            if ledger_short.is_none() {
                if let Err(ClaimError::Short(s)) = l.claim(pkg(5 + i as u8), &wants) {
                    ledger_short = Some((i, s.need, s.free));
                }
            }
            if fit_short.is_none() {
                match crate::fits_now(&need, &pools) {
                    Some(s) => fit_short = Some((i, s.need, s.free)),
                    None => crate::take(&need, &mut pools),
                }
            }
        }
        assert_eq!(ledger_short, fit_short, "case {n}");
    }
}

#[test]
fn sum_pool_outside_the_dsp_rule_adds_claims() {
    let mut l = ResourceLedger::new();
    let slots = key(Owner::Core, LIMITS);
    l.declare(Owner::Core, &sum(LIMITS, 10)).unwrap();
    l.claim(pkg(1), &[want(slots, 4)]).unwrap();
    l.claim(pkg(2), &[want(slots, 6)]).unwrap();
    // exactly full is fine, one more is not
    assert_eq!(
        l.claim(pkg(3), &[want(slots, 1)]),
        Err(ClaimError::Short(PoolShort {
            pool: slots,
            need: 1,
            free: 0,
            holder: Some(pkg(1))
        }))
    );
    let mut rows = [PoolReport {
        pool: slots,
        limit: 0,
        used: 0,
        largest: 0,
        limit_kind: 0,
        label: [0; 4],
    }; 1];
    assert_eq!(l.report(&mut rows), 1);
    assert_eq!((rows[0].used, rows[0].largest), (10, 0));
    l.release(pkg(1));
    l.claim(pkg(3), &[want(slots, 4)]).unwrap();
}

/// A pool that is over its limit already (the tests lower the limit under existing claims; no claim can do it) refuses a claim that adds to it, through the
/// pool itself or through a pool that draws from it, and lets a claim that adds nothing to it through.
#[test]
fn pool_over_its_limit_refuses_only_claims_that_add_to_it() {
    let mut l = ResourceLedger::new();
    let parent = key(Owner::Core, DSP);
    let other = key(Owner::Core, LIMITS);
    l.declare(Owner::Core, &sum(DSP, 10)).unwrap();
    l.declare(Owner::Core, &sum(LIMITS, 5)).unwrap();
    let child_decl = ResourceDecl {
        draws_from: Some(parent),
        ..sum(FX, 100)
    };
    l.declare(Owner::Package(pkg(1)), &child_decl).unwrap();
    let child = key(Owner::Package(pkg(1)), FX);
    l.claim(pkg(2), &[want(parent, 4)]).unwrap();
    l.claim(pkg(3), &[want(child, 4)]).unwrap();
    // the device now reports less capacity: the parent holds 8 against a limit of 6
    let slot = l.find(parent).unwrap();
    l.pools[slot].as_mut().unwrap().limit = 6;
    assert_eq!(
        l.fits(&[want(parent, 1)]),
        Err(PoolShort {
            pool: parent,
            need: 1,
            free: 0,
            holder: Some(pkg(2))
        })
    );
    // through the child: the parent is named, with nothing free
    assert_eq!(
        l.claim(pkg(4), &[want(child, 1)]),
        Err(ClaimError::Short(PoolShort {
            pool: parent,
            need: 1,
            free: 0,
            holder: Some(pkg(2))
        }))
    );
    // a claim that adds nothing to the parent is not blamed for the overflow
    l.claim(pkg(4), &[want(other, 5)]).unwrap();
    l.claim(pkg(4), &[want(child, 0)]).unwrap();
}

#[test]
fn full_claims_table_is_not_a_pool_shortage() {
    let mut l = ResourceLedger::new();
    let pools: Vec<PoolKey> = (0..MAX_POOLS as u32)
        .map(|n| {
            l.declare(Owner::Core, &sum(100 + n, u32::MAX)).unwrap();
            key(Owner::Core, 100 + n)
        })
        .collect();
    // fill every claim row: consumers claim pools in turn until the budget (`MAX_CLAIMS`) is used
    let mut rows = 0;
    let mut consumer = 0u8;
    while rows < MAX_CLAIMS {
        let n = (MAX_CLAIMS - rows).min(MAX_POOLS);
        let wants: Vec<Want> = pools[..n].iter().map(|&p| want(p, 1)).collect();
        l.claim(pkg(consumer), &wants).unwrap();
        rows += n;
        consumer += 1;
    }
    // past it the table is full: a distinct error, and nothing changes
    let last = pkg(consumer);
    assert_eq!(l.claim(last, &[want(pools[0], 1)]), Err(ClaimError::Full));
    // a consumer that holds a row adds to it without a new row
    l.claim(pkg(0), &[want(pools[0], 1)]).unwrap();
    // releasing a consumer gives its rows back
    l.release(pkg(0));
    l.claim(last, &[want(pools[0], 1)]).unwrap();
}

#[test]
fn the_ledger_bounds_are_budget_values_not_the_capacity_reply() {
    // a platform pool for each claimed hook site of the services fits beside the core and the service pools, and is not tied to a page of CAPACITY entries (a reply pages)
    assert!(MAX_POOLS > dkrt_sdk::proto::POOL_PAGE_MAX);
    assert_eq!(MAX_POOLS, dkrt_sdk::POOL_MAX);
    assert_eq!(MAX_CLAIMS, dkrt_sdk::CLAIM_MAX);
}

#[test]
fn a_pool_is_retired_alone_when_nothing_claims_or_draws_from_it() {
    let mut l = ResourceLedger::new();
    let site = key(Owner::Core, 7);
    let other = key(Owner::Core, 8);
    l.declare(Owner::Core, &sum(7, 1)).unwrap();
    l.declare(Owner::Core, &sum(8, 1)).unwrap();
    l.claim(pkg(1), &[want(site, 1)]).unwrap();
    assert!(l.has(site) && l.has(other));
    assert_eq!(l.retire(site), Err(LedgerError::InUse));
    l.release(pkg(1));
    assert_eq!(l.retire(site), Ok(()));
    assert!(!l.has(site) && l.has(other), "only that pool goes");
    // a pool that is not declared is nothing to retire
    assert_eq!(l.retire(site), Ok(()));
}

#[test]
fn claims_table_rows_are_eight_bytes() {
    assert_eq!(core::mem::size_of::<Option<claim::Claim>>(), 8);
    assert_eq!(
        core::mem::size_of::<[Option<claim::Claim>; MAX_CLAIMS]>(),
        8 * MAX_CLAIMS
    );
}

fn changes_nothing(l: &ResourceLedger) -> Vec<PoolReport> {
    let mut rows = [PoolReport::EMPTY; MAX_POOLS];
    let n = l.report(&mut rows);
    rows[..n].to_vec()
}

#[test]
fn fits_with_counts_pending_pools_and_the_wants_on_them_and_changes_nothing() {
    let (l, tokens) = with_tokens();
    let before = changes_nothing(&l);
    let own = key(Owner::Package(pkg(5)), LIMITS);
    let pool = sum(LIMITS, 3);
    let pending = [(Owner::Package(pkg(5)), &pool)];
    // package 5 declares a pool of 3 and package 6 wants 3 of it and 1 of the tokens
    let ok = [want(own, 3), want(tokens, 1)];
    assert_eq!(l.fits_with(&pending, &[], &[(pkg(6), &ok)]), Ok(()));
    let over = [want(own, 4)];
    assert_eq!(
        l.fits_with(&pending, &[], &[(pkg(6), &over)]),
        Err(FitError::Short(PoolShort {
            pool: own,
            need: 4,
            free: 3,
            holder: None
        }))
    );
    // without the pending pool the want names a pool nobody declared
    assert_eq!(
        l.fits_with(&[], &[], &[(pkg(6), &ok)]),
        Err(FitError::Short(PoolShort {
            pool: own,
            need: 3,
            free: 0,
            holder: None
        }))
    );
    assert_eq!(changes_nothing(&l), before);
    assert_eq!(l.fits(&[want(tokens, 2)]), Ok(()));
}

#[test]
fn fits_with_refuses_a_pending_pool_that_cannot_be_declared() {
    let (l, _) = with_tokens();
    let dup = sum(TOKENS, 2);
    assert_eq!(
        l.fits_with(&[(Owner::Package(pkg(1)), &dup)], &[], &[]),
        Err(FitError::Pool(LedgerError::Duplicate))
    );
    let orphan = ResourceDecl {
        draws_from: Some(key(Owner::Core, 99)),
        ..sum(LIMITS, 1)
    };
    assert_eq!(
        l.fits_with(&[(Owner::Package(pkg(2)), &orphan)], &[], &[]),
        Err(FitError::Pool(LedgerError::UnknownParent))
    );
}

#[test]
fn pool_report_gives_one_pool_without_a_table_of_rows() {
    let (mut l, tokens) = with_tokens();
    l.claim(pkg(2), &[want(tokens, 1)]).unwrap();
    let r = l.pool_report(tokens).unwrap();
    assert_eq!((r.limit(), r.used(), r.largest()), (2, 1, 1));
    assert_eq!(l.pool_report(key(Owner::Core, 99)), None);
    // the table report has the same row
    let mut rows = [PoolReport::EMPTY; 4];
    assert_eq!(l.report(&mut rows), 1);
    assert_eq!(rows[0], r);
}

#[test]
fn fits_with_on_a_full_table_reuses_the_slots_of_released_owners() {
    let mut l = ResourceLedger::new();
    for n in 0..MAX_POOLS as u32 {
        l.declare(Owner::Package(pkg(1)), &sum(100 + n, 1)).unwrap();
    }
    let before = changes_nothing(&l);
    let fresh = sum(7, 1);
    let pending = [(Owner::Package(pkg(2)), &fresh)];
    assert_eq!(
        l.fits_with(&pending, &[], &[]),
        Err(FitError::Pool(LedgerError::Full))
    );
    // package 1 is released (a reload): its slots are free for the pending pool
    assert_eq!(l.fits_with(&pending, &[pkg(1)], &[]), Ok(()));
    assert_eq!(changes_nothing(&l), before);
}

#[test]
fn fits_with_counts_the_claims_of_released_owners_as_returned() {
    let (mut l, tokens) = with_tokens();
    l.claim(pkg(2), &[want(tokens, 2)]).unwrap();
    let again = [want(tokens, 2)];
    assert!(l.fits_with(&[], &[], &[(pkg(2), &again)]).is_err());
    assert_eq!(l.fits_with(&[], &[pkg(2)], &[(pkg(2), &again)]), Ok(()));
    // another consumer's claim stays counted
    l.release(pkg(2));
    l.claim(pkg(3), &[want(tokens, 1)]).unwrap();
    assert!(l.fits_with(&[], &[pkg(2)], &[(pkg(2), &again)]).is_err());
}

#[test]
fn fits_with_replaces_the_pools_of_a_released_owner() {
    let (mut l, tokens) = with_tokens();
    l.claim(pkg(2), &[want(tokens, 2)]).unwrap();
    // the service (1) and its consumer (2) reload: the pool is declared again with the same limit
    let pool = sum(TOKENS, 2);
    let pending = [(Owner::Package(pkg(1)), &pool)];
    let again = [want(tokens, 2)];
    assert_eq!(
        l.fits_with(&pending, &[pkg(1), pkg(2)], &[(pkg(2), &again)]),
        Ok(())
    );
    let more = [want(tokens, 3)];
    assert!(l
        .fits_with(&pending, &[pkg(1), pkg(2)], &[(pkg(2), &more)])
        .is_err());
}

#[test]
fn fits_with_applies_the_per_voice_aggregate_to_pending_wants() {
    // 8 voices, 20 units of headroom: the largest voice claim counts for every voice
    let (l, voice, fx) = dsp_ledger(8, 20, VoiceTerms::NONE);
    let two = [want(voice, 2)];
    let four = [want(fx, 4)];
    // voice claims of 2 count 16 and the effects add 4: 20 fits
    assert_eq!(
        l.fits_with(&[], &[], &[(pkg(3), &two), (pkg(4), &four)]),
        Ok(())
    );
    // a second voice claim of 2 adds nothing (the largest counts), a larger one does
    let two_again = [want(voice, 2)];
    assert_eq!(
        l.fits_with(
            &[],
            &[],
            &[(pkg(3), &two), (pkg(5), &two_again), (pkg(4), &four)]
        ),
        Ok(())
    );
    let three = [want(voice, 3)];
    assert!(l
        .fits_with(
            &[],
            &[],
            &[(pkg(3), &two), (pkg(5), &three), (pkg(4), &four)]
        )
        .is_err());
}

#[test]
fn fits_with_follows_draws_from_of_a_pending_pool() {
    let mut l = ResourceLedger::new();
    let parent = key(Owner::Core, DSP);
    l.declare(Owner::Core, &sum(DSP, 100)).unwrap();
    let child = ResourceDecl {
        draws_from: Some(parent),
        ..sum(FX, 1000)
    };
    let pending = [(Owner::Package(pkg(1)), &child)];
    let fx = key(Owner::Package(pkg(1)), FX);
    let fits = [want(fx, 100)];
    let over = [want(fx, 101)];
    assert_eq!(l.fits_with(&pending, &[], &[(pkg(2), &fits)]), Ok(()));
    assert_eq!(
        l.fits_with(&pending, &[], &[(pkg(2), &over)]),
        Err(FitError::Short(PoolShort {
            pool: parent,
            need: 101,
            free: 100,
            holder: None
        }))
    );
}

#[test]
fn a_shortage_names_the_last_owner_own_need_against_what_the_owners_before_it_left() {
    let mut l = ResourceLedger::new();
    l.declare(Owner::Package(pkg(1)), &sum(TOKENS, 4)).unwrap();
    let pool = key(Owner::Package(pkg(1)), TOKENS);
    let three = [want(pool, 3)];
    assert_eq!(
        l.fits_with(&[], &[], &[(pkg(2), &three), (pkg(3), &three)]),
        Err(FitError::Short(PoolShort {
            pool,
            need: 3,
            free: 1,
            holder: Some(pkg(2))
        }))
    );
}

/// A pool that loses capacity until restart (`lower`) refuses a claim that no longer fits and keeps the claims it holds; lowering past 0 stops at 0 and an undeclared pool is
/// nothing to do.
#[test]
fn lower_takes_capacity_from_the_limit_and_keeps_existing_claims() {
    let (mut l, tokens) = with_tokens();
    l.claim(pkg(2), &[want(tokens, 1)]).unwrap();
    l.lower(tokens, 1);
    assert_eq!(l.pool_report(tokens).unwrap().limit, 1);
    assert_eq!(l.pool_report(tokens).unwrap().used, 1);
    assert_eq!(
        l.claim(pkg(3), &[want(tokens, 1)]),
        Err(ClaimError::Short(PoolShort {
            pool: tokens,
            need: 1,
            free: 0,
            holder: Some(pkg(2))
        }))
    );
    l.lower(tokens, 9);
    assert_eq!(l.pool_report(tokens).unwrap().limit, 0);
    l.lower(key(Owner::Core, LIMITS), 1);
}

#[test]
fn a_claim_at_run_time_holds_a_place_once_beside_the_header_claim() {
    let mut l = ResourceLedger::new();
    let key = PoolKey::new(Owner::Core, 7);
    l.declare(Owner::Core, &ResourceDecl::new(7, 5, Aggregate::Sum))
        .unwrap();
    let who = OwnerId(2);
    // beside what its header claimed
    l.claim(who, &[Want::new(key, 1)]).unwrap();
    let used = |l: &ResourceLedger| l.pool_report(key).unwrap().used();
    for place in [0, 1, 1, 2, 3] {
        l.claim_place(who, key, place).unwrap();
    }
    assert_eq!(used(&l), 5, "a place is held once");
    // a consumer with several rows adds its want once, on top of all of them
    assert_eq!(
        l.fits_with(&[], &[], &[(who, &[Want::new(key, 1)])]),
        Err(FitError::Short(PoolShort {
            pool: key,
            need: 1,
            free: 0,
            holder: Some(who)
        }))
    );
    assert!(l.claim_place(OwnerId(9), key, 4).is_err());
    l.release_place(who, key, 1);
    l.release_place(who, key, 1);
    assert_eq!(used(&l), 4, "a place goes back once");
    // a consumer that holds nothing, and a place it does not hold: nothing to do
    l.release_place(OwnerId(9), key, 2);
    l.release_place(who, key, 4);
    assert_eq!(used(&l), 4);
    // no run-time release gives back what the header claimed
    for place in 0..=u8::MAX {
        l.release_place(who, key, place);
    }
    assert_eq!(used(&l), 1);
    l.release(who);
    assert_eq!(used(&l), 0);
}

#[test]
fn the_largest_holder_is_the_one_with_most_units_over_all_its_claims() {
    let key = PoolKey::new(Owner::Core, 1);
    let mut ledger = ResourceLedger::new();
    ledger
        .declare(Owner::Core, &ResourceDecl::new(1, 9, Aggregate::Sum))
        .unwrap();
    assert_eq!(ledger.largest_holder(key), None);
    ledger.claim(OwnerId(7), &[Want::new(key, 2)]).unwrap();
    ledger.claim_place(OwnerId(3), key, 1).unwrap();
    ledger.claim_place(OwnerId(3), key, 2).unwrap();
    // equals: the earlier claim
    assert_eq!(ledger.largest_holder(key), Some((OwnerId(7), 2)));
    ledger.claim_place(OwnerId(3), key, 3).unwrap();
    assert_eq!(ledger.largest_holder(key), Some((OwnerId(3), 3)));
}
