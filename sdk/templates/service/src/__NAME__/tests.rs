use super::*;

const A: ConsumerId = ConsumerId::new(1);
const B: ConsumerId = ConsumerId::new(2);

fn holding(module: ConsumerId, keys: &[u32]) -> __CAMEL__ {
    let mut owner = __CAMEL__::default();
    for &key in keys {
        owner.claim(module, key).unwrap();
    }
    owner
}

#[test]
fn a_release_gives_back_the_items_of_that_module_only() {
    let mut owner = holding(A, &[1, 2]);
    owner.claim(B, 3).unwrap();
    owner.release(A);
    owner.release(A);
    let mut only_b = __CAMEL__::default();
    only_b.items[2] = Some(Item { module: B, key: 3 });
    assert_eq!(owner, only_b);
}

#[test]
fn a_claim_of_a_held_item_takes_no_second_place() {
    let mut owner = holding(A, &[1]);
    owner.claim(A, 1).unwrap();
    assert_eq!(owner, holding(A, &[1]));
}

#[test]
fn a_full_pool_refuses_and_changes_nothing() {
    let mut owner = holding(A, &[1, 2, 3, 4]);
    assert_eq!(owner.claim(B, 5), Err(E_POOL));
    assert_eq!(owner, holding(A, &[1, 2, 3, 4]));
}
