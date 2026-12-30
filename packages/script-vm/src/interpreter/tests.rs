extern crate std;

use crate::error::Error;
use crate::inputs::{Inputs, Mask};
use crate::isa::*;
use crate::script_vm::ScriptVm;
use crate::test_file::{file, signed, word};

fn run(functions: &[(u8, u8, &[u32])]) -> Result<Mask, Error> {
    let mut vm = ScriptVm::new();
    vm.load(&file(functions)).unwrap();
    vm.run(&Inputs::new(0, 16))
}

fn turns(count: i16) -> Result<Mask, Error> {
    run(&[(
        1,
        4,
        &[
            signed(LDI, 1, 0),
            signed(LDI, 2, count),
            signed(FORCHK, 1, 1),
            signed(FORNEXT, 1, -1),
            word(NONE, 3, 0, 0),
            word(RET, 3, 0, 0),
        ],
    )])
}

#[test]
fn a_loop_runs_to_the_budget_and_no_further() {
    let most = BUDGET as i16 + 1;
    assert_eq!(turns(most), Ok([0; MASK_BYTES]));
    assert_eq!(turns(most + 1), Err(Error::Budget));
}

#[test]
fn calls_stop_at_the_call_depth() {
    // the function calls itself: the compiler refuses this, and the interpreter must stop it
    let recurse = [word(CALL, 1, 1, 0), word(RETV, 0, 0, 0)];
    let entry = [word(CALL, 1, 1, 0), word(RETV, 0, 0, 0)];
    assert_eq!(run(&[(1, 2, &entry), (0, 2, &recurse)]), Err(Error::Memory));
}

#[test]
fn a_list_that_is_no_list_is_an_index_error() {
    let code = [signed(LDI, 1, 999), word(LEN, 2, 1, 0), word(RETV, 0, 0, 0)];
    assert_eq!(run(&[(1, 4, &code)]), Err(Error::Index));
}

#[test]
fn a_failed_run_does_not_change_the_next_one() {
    let mut vm = ScriptVm::new();
    let code = [word(TRIGS, 1, 0, 0), word(RET, 1, 0, 0)];
    let bytes = file(&[(1, 4, &code)]);
    vm.load(&bytes).unwrap();
    let trigs = [0x55; MASK_BYTES];
    let want = vm.run(&Inputs::new(0, 16).trigs(&trigs)).unwrap();
    assert_eq!(want[..2], [0x55, 0x55]);
    assert_eq!(vm.load(&bytes[..bytes.len() - 1]), Err(Error::BadFile));
    assert_eq!(vm.run(&Inputs::new(0, 16).trigs(&trigs)), Ok(want));
}

#[test]
fn a_run_without_a_script_is_refused() {
    assert_eq!(ScriptVm::new().run(&Inputs::new(0, 16)), Err(Error::Empty));
}

/// The result of `functions` in a VM that ran `before` first, and in a new VM.
fn after(before: &[u32], functions: &[u32]) -> [Result<Mask, Error>; 2] {
    let inputs = Inputs::new(0, 16);
    let mut vm = ScriptVm::new();
    vm.load(&file(&[(1, 8, before)])).unwrap();
    vm.run(&inputs).unwrap();
    vm.load(&file(&[(1, 8, functions)])).unwrap();
    [vm.run(&inputs), run(&[(1, 8, functions)])]
}

#[test]
fn a_register_of_the_run_before_reads_as_zero() {
    let leave = [signed(LDI, 1, 5), word(NONE, 2, 0, 0), word(RET, 2, 0, 0)];
    // sets the step in register 1, which this script never writes
    let read = [
        word(NONE, 2, 0, 0),
        signed(LDI, 3, 1),
        word(SETIDX, 2, 1, 3),
        word(RET, 2, 0, 0),
    ];
    let [reused, fresh] = after(&leave, &read);
    assert_eq!(reused, fresh);
}

#[test]
fn a_list_of_the_run_before_reads_as_zeros() {
    // a list of ones where the second script reserves space that it does not fill
    let mut leave = std::vec![word(NONE, 1, 0, 0), signed(LDI, 3, 1)];
    for step in 0..16 {
        leave.extend([signed(LDI, 2, step), word(SETIDX, 1, 2, 3)]);
    }
    leave.push(word(RET, 1, 0, 0));
    // register 2 is a forged handle into that space; step LEN(it) is set
    let read = [
        signed(LDI, 1, 20),
        word(NEWI, 3, 1, 0),
        signed(LDI, 2, 40),
        word(LEN, 4, 2, 0),
        word(NONE, 5, 0, 0),
        signed(LDI, 6, 1),
        word(SETIDX, 5, 4, 6),
        word(RET, 5, 0, 0),
    ];
    let [reused, fresh] = after(&leave, &read);
    assert_eq!(reused, fresh);
}
