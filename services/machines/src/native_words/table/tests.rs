use super::*;

#[test]
fn a_type_holds_the_code_of_each_word_until_given_back() {
    let table = NativeTable::new();
    let words = NativeWords::over(&table);
    assert_eq!(
        table.count.load(Relaxed),
        0,
        "no code: the gates ask nothing"
    );
    words.take(16, 2, 29, [0x140, 0x141]);
    assert_eq!(table.count.load(Relaxed), MAX_MACH as u32);
    assert_eq!(table.word.load(Relaxed), 29);
    assert_eq!(table.first.load(Relaxed), 16);
    assert_eq!(table.codes[2].load(Relaxed), 0x0140_0141);
    words.take(16, 2, 29, [0x140, 0]);
    assert_eq!(table.codes[2].load(Relaxed), 0x0140_0000);
    words.give_back(2);
    assert!(table.codes.iter().all(|t| t.load(Relaxed) == 0));
    assert_eq!(table.count.load(Relaxed), 0);
}
