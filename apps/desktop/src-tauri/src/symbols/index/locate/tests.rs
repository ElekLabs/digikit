use super::*;
use crate::symbols::index::tests::Release;

fn at(cpu: Processor, address: u32, ret: bool) -> Address {
    Address { cpu, address, ret }
}

/// The entry and offset of each answer.
fn found(release: &Release, addresses: &[Address]) -> Vec<Option<(i64, i64)>> {
    let located = release.index().locate(addresses).unwrap();
    located
        .into_iter()
        .map(|one| match one {
            Location::Found(one) => Some((one.function.entry, one.offset)),
            Location::Unknown => None,
            Location::NoDatabase => panic!("the database is there"),
        })
        .collect()
}

#[test]
fn an_address_inside_a_function_is_found_in_the_units_of_its_processor() {
    let release = Release::new();
    // 64 bytes: 32 short words of the DSP, 64 addresses of the main processor
    let answers = found(
        &release,
        &[
            at(Processor::Sharc, 0x1100, false),
            at(Processor::Sharc, 0x111f, false),
            at(Processor::Sharc, 0x1120, false),
            at(Processor::Coldfire, 0x4000_103f, false),
            at(Processor::Coldfire, 0x4000_1040, false),
            at(Processor::Coldfire, 0x10, false),
        ],
    );
    assert_eq!(
        answers,
        [
            Some((0x1100, 0)),
            Some((0x1100, 0x1f)),
            None,
            Some((0x4000_1000, 0x3f)),
            None,
            None,
        ]
    );
}

#[test]
fn a_return_address_belongs_to_the_function_of_the_call() {
    let release = Release::new();
    let after_last_call = 0x4000_1040;
    let answers = found(
        &release,
        &[
            at(Processor::Coldfire, after_last_call, true),
            at(Processor::Coldfire, 0x4000_2000, true),
        ],
    );
    assert_eq!(answers, [Some((0x4000_1000, 0x40)), None]);
}

#[test]
fn a_processor_without_a_database_says_so() {
    let release = Release::new();
    std::fs::remove_file(&release.main).unwrap();
    let answers = release
        .index()
        .locate(&[
            at(Processor::Coldfire, 0x4000_1000, false),
            at(Processor::Sharc, 0x1000, false),
            at(Processor::Sharc, 0x10, false),
        ])
        .unwrap();
    assert!(matches!(
        answers[..],
        [Location::NoDatabase, Location::Found(_), Location::Unknown]
    ));
}
