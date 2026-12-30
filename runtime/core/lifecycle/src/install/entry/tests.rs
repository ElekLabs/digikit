use super::*;

#[test]
fn an_entry_reports_the_cpu_of_its_site_or_slot() {
    let s = SiteRef::new(Cpu::ColdFire, 0x100);
    let bytes = PatchBytes::new(&[1, 2]).unwrap();
    assert_eq!(Entry::Hook { site: s, target: 1 }.cpu(), Cpu::ColdFire);
    assert_eq!(Entry::Patch { site: s, bytes }.cpu(), Cpu::ColdFire);
    assert_eq!(
        Entry::Slot {
            slot: SlotRef::new(Cpu::Sharc, 3),
            target: 1
        }
        .cpu(),
        Cpu::Sharc
    );
}

#[test]
fn patch_bytes_are_bounded() {
    assert_eq!(
        PatchBytes::new(&[9; MAX_PATCH]).unwrap().as_slice(),
        [9; MAX_PATCH]
    );
    assert!(PatchBytes::new(&[0; MAX_PATCH + 1]).is_none());
}
