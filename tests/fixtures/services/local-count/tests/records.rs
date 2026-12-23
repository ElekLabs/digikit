//! The rule of the `local_count_item` records and the owner over `FakeCore`.
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Records};
use dkrt_sdk::records::KIND_LOCAL_COUNT_ITEM;
use dkrt_svc_local_count::records::{key_of, validate, what, BODY_LEN};
use dkrt_svc_local_count::{LocalCount, POISON_KEY};
use dkrt_test_support::FakeCore;

fn problems(bodies: &[&[u8]]) -> Vec<&'static str> {
    let mut out = vec![];
    validate(KIND_LOCAL_COUNT_ITEM, bodies, &mut |p| out.push(p.what));
    out
}

#[test]
fn an_item_with_a_key_of_its_own_passes() {
    assert_eq!(BODY_LEN, 4);
    assert!(problems(&[&[0, 0, 0, 1], &[0, 0, 0, 2]]).is_empty());
}

#[test]
fn a_short_body_a_zero_key_and_a_key_twice_are_refused_each_for_its_reason() {
    assert_eq!(problems(&[&[0, 0, 1]]), [what::SIZE]);
    assert_eq!(problems(&[&[0, 0, 0, 0]]), [what::KEY]);
    assert_eq!(problems(&[&[0, 0, 0, 7], &[0, 0, 0, 7]]), [what::KEY_TWICE]);
}

#[test]
fn a_kind_of_another_service_is_not_judged() {
    let mut out = 0;
    validate(KIND_LOCAL_COUNT_ITEM + 1, &[&[1]], &mut |_| out += 1);
    assert_eq!(out, 0);
}

#[test]
fn a_consumer_that_goes_down_gives_its_item_back() {
    let _g = dkrt_test_support::contract::locked();
    let core = FakeCore::new();
    let mut owner = *dkrt_test_support::start_boxed::<LocalCount>(&core).unwrap();
    let who = Consumer::new(ConsumerId::new(3), &[]);
    owner
        .apply(&core, KIND_LOCAL_COUNT_ITEM, &[0, 0, 0, 9], &who)
        .unwrap();
    assert_eq!((owner.held(), owner.key_of(3)), (1, Some(9)));
    Provider::detach(&mut owner, &core, ConsumerId::new(3));
    assert_eq!((owner.held(), owner.key_of(3)), (0, None));
    assert_eq!(key_of(&[0, 0]), None);
}

#[test]
#[should_panic(expected = "index out of bounds")]
fn the_poison_key_makes_the_owner_index_out_of_bounds() {
    let _g = dkrt_test_support::contract::locked();
    let core = FakeCore::new();
    let mut owner = *dkrt_test_support::start_boxed::<LocalCount>(&core).unwrap();
    let who = Consumer::new(ConsumerId::new(3), &[]);
    let _ = owner.apply(
        &core,
        KIND_LOCAL_COUNT_ITEM,
        &POISON_KEY.to_be_bytes(),
        &who,
    );
}
