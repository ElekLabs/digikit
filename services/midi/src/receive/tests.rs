//! One message at a time, as the MIDI task takes it.
use super::*;
use crate::fake::FakeFirmware;
use crate::mappings::{Mapping, CC, NRPN, STOCK};
use crate::stock_call::limits;
use dkrt_abi::profiles;
use dkrt_test_support::FakeCore;
use std::vec::Vec;

/// What the MIDI task has of its own, over a made firmware.
struct Task<'a> {
    sources: Sources,
    firmware: &'a FakeFirmware,
}

impl<'a> Task<'a> {
    fn new(firmware: &'a FakeFirmware) -> Task<'a> {
        Task {
            sources: Sources::new(),
            firmware,
        }
    }

    /// True when the message was taken.
    fn send(&self, message: [u8; 3]) -> bool {
        let receiver = Receiver {
            sources: &self.sources,
            word: self.firmware.word,
            mappings: self.firmware.mappings,
            calls: self.firmware.calls,
        };
        receiver.receive(message, self.firmware, limits(profiles::DT2.id))
    }
}

/// Saves `mappings` and makes each live for the stock knob 36 on any machine.
fn live(firmware: &FakeFirmware, mappings: &[Mapping]) {
    let core = FakeCore::new();
    let dt2 = limits(profiles::DT2.id).unwrap();
    for (slot, m) in mappings.iter().enumerate() {
        // SAFETY: one thread
        unsafe {
            if slot == 0 {
                firmware.mappings.load(&core).unwrap();
            }
            firmware.mappings.add(&core, m, dt2).unwrap();
        }
        firmware
            .mappings
            .set_live(slot, Mappings::word(36, crate::mappings::ANY_MACHINE));
    }
}

fn knob(source: u8, number: u16, track: u8) -> Mapping {
    Mapping {
        number,
        source,
        target: STOCK << 5 | track,
        to: 127,
        code: 36,
        ..Mapping::NONE
    }
}

fn two_mappings(firmware: &FakeFirmware) {
    live(firmware, &[knob(CC << 4, 20, 0), knob(CC << 4, 20, 1)]);
}

#[test]
fn the_count_is_up_in_each_call_and_down_after_the_message() {
    let firmware = FakeFirmware::default();
    firmware.knob(36, 7);
    two_mappings(&firmware);
    let calls = firmware.calls;
    assert!(Task::new(&firmware).send([0xb0, 20, 64]));
    assert_eq!(*firmware.busy_in_call.borrow(), [true, true]);
    assert!(!calls.busy());
}

#[test]
fn a_message_with_no_mapping_asks_the_firmware_nothing() {
    let firmware = FakeFirmware::default();
    two_mappings(&firmware);
    assert!(!Task::new(&firmware).send([0xb0, 21, 64]));
    assert!(firmware.objects.borrow().is_empty());
}

/// The messages of `stream` that the firmware's handler sees, in their order.
fn passed(task: &Task, stream: &[[u8; 3]]) -> Vec<[u8; 3]> {
    stream.iter().copied().filter(|&m| !task.send(m)).collect()
}

#[test]
fn an_nrpn_without_a_mapping_reaches_the_firmware_whole_while_another_is_mapped() {
    let firmware = FakeFirmware::default();
    firmware.knob(36, 7);
    live(&firmware, &[knob(NRPN << 4, 1 << 7 | 20, 0)]);
    let task = Task::new(&firmware);
    let other = [[0xb0, 99, 1], [0xb0, 98, 21], [0xb0, 6, 5], [0xb0, 38, 6]];
    let mapped = [[0xb0, 99, 1], [0xb0, 98, 20], [0xb0, 6, 5], [0xb0, 38, 6]];
    assert_eq!(passed(&task, &other), other);
    // the number goes to the firmware, the data does not
    assert_eq!(passed(&task, &mapped), mapped[..2]);
    assert_eq!(passed(&task, &other), other);
}

#[test]
fn a_mapped_control_in_the_middle_of_an_nrpn_leaves_both_as_they_are() {
    let firmware = FakeFirmware::default();
    firmware.knob(36, 7);
    live(
        &firmware,
        &[knob(CC << 4, 74, 0), knob(NRPN << 4, 1 << 7 | 20, 1)],
    );
    let task = Task::new(&firmware);
    let stream = [
        [0xb0, 99, 1],
        [0xb0, 98, 20],
        [0xb0, 74, 64],
        [0xb0, 6, 100],
    ];
    assert_eq!(passed(&task, &stream), stream[..2]);
    let sets: Vec<_> = firmware
        .received
        .borrow()
        .iter()
        .map(|&(_, _, raw, track)| (track, raw >> 8))
        .collect();
    assert_eq!(sets, [(0, 64), (1, 100)]);
}

#[test]
fn what_follows_a_learned_nrpn_stays_with_us_to_the_end_of_its_data() {
    let firmware = FakeFirmware::default();
    let task = Task::new(&firmware);
    firmware.word.arm(false);
    let stream = [[0xb0, 99, 1], [0xb0, 98, 20], [0xb0, 6, 5], [0xb0, 38, 6]];
    assert_eq!(passed(&task, &stream), stream[..2]);
    assert_eq!(firmware.word.take(), Some((NRPN << 4, 1 << 7 | 20)));
    // further data of the number, with no mapping that is live yet
    assert!(task.send([0xb0, 38, 7]) && task.send([0xb0, 6, 8]));
    // LEARN waits for the next knob's control: the same control can be it again
    firmware.word.arm(false);
    assert!(task.send([0xb0, 6, 9]));
    assert_eq!(firmware.word.take(), Some((NRPN << 4, 1 << 7 | 20)));
    // the next number is the firmware's again
    let next = [[0xb0, 99, 1], [0xb0, 98, 21], [0xb0, 6, 5], [0xb0, 38, 6]];
    assert_eq!(passed(&task, &next), next);
}

#[test]
fn another_control_ends_what_belongs_to_a_learned_nrpn() {
    let firmware = FakeFirmware::default();
    let task = Task::new(&firmware);
    firmware.word.arm(false);
    passed(&task, &[[0xb0, 99, 1], [0xb0, 98, 20], [0xb0, 6, 5]]);
    assert!(!task.send([0xb0, 74, 1]));
    assert!(!task.send([0xb0, 38, 6]));
}
