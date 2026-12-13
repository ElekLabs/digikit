use super::*;

#[test]
fn the_subject_is_the_published_instance_until_its_guard_drops_and_the_previous_one_comes_back()
{
    let (mut a, mut b) = (1u32, 2u32);
    let outer = SubjectGuard::publish(&mut a);
    assert_eq!(subject::<u32, _>(|v| *v), 1);
    {
        let _inner = SubjectGuard::publish(&mut b);
        subject::<u32, _>(|v| *v += 10);
        assert_eq!(subject::<u32, _>(|v| *v), 12);
    }
    assert_eq!(subject::<u32, _>(|v| *v), 1);
    drop(outer);
    assert!(std::panic::catch_unwind(|| subject::<u32, _>(|v| *v)).is_err());
}

#[test]
fn a_subject_of_another_type_or_a_nested_call_is_refused_and_the_registry_recovers() {
    let mut a = 5u32;
    let _g = SubjectGuard::publish(&mut a);
    assert!(std::panic::catch_unwind(|| subject::<u64, _>(|v| *v)).is_err());
    assert!(
        std::panic::catch_unwind(|| subject::<u32, _>(|_| subject::<u32, _>(|v| *v))).is_err()
    );
    assert_eq!(
        subject::<u32, _>(|v| *v),
        5,
        "a refused nesting leaves the cell usable"
    );
}
