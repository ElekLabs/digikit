//! Runs every case of `script-vm.contract.test.json` on the host build.
//! The bytes in `script-vm.bytecode.json` come from the compiler, so this also checks the writer.
//! The wasm build runs the same cases (`packages/script-lang/tests/script-vm.wasm.test.ts`).

use script_vm::{Error, Inputs, MASK_BYTES, Mask, ScriptVm};
use serde_json::Value;

fn table() -> Vec<Value> {
    let table: Value = serde_json::from_str(include_str!("script-vm.contract.test.json")).unwrap();
    table["cases"].as_array().unwrap().clone()
}

fn bytecode(script: &str) -> Vec<u8> {
    let all: Value = serde_json::from_str(include_str!("script-vm.bytecode.json")).unwrap();
    let hex = all[script].as_str().unwrap();
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

fn mask(steps: &str) -> Mask {
    let mut mask = [0; MASK_BYTES];
    for (s, _) in steps.chars().enumerate().filter(|(_, c)| *c == 'x') {
        mask[s / 8] |= 1 << (s % 8);
    }
    mask
}

fn steps(mask: &Mask, length: usize) -> String {
    (0..length)
        .map(|s| {
            if mask[s / 8] >> (s % 8) & 1 == 1 {
                'x'
            } else {
                '.'
            }
        })
        .collect()
}

/// The fold of finding 247 over the steps of one pass.
fn checksum(mask: &Mask, length: usize) -> u64 {
    (0..length).fold(0, |h, s| {
        let hit = if mask[s / 8] >> (s % 8) & 1 == 1 {
            s as u64 + 1
        } else {
            0
        };
        (h * 31 + hit) & 0xff_ffff
    })
}

#[test]
fn every_case_of_the_table() {
    let mut vm = ScriptVm::new();
    for case in table() {
        let script = case["script"].as_str().unwrap();
        let length = case["length"].as_u64().unwrap() as usize;
        let name = format!("{script} {case}");
        vm.load(&bytecode(script)).unwrap();
        let params: Vec<i32> = case["params"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| v.as_i64().unwrap() as i32)
            .collect();
        let mut previous = mask(case["previous"].as_str().unwrap_or(""));
        let inputs = Inputs::new(0, length)
            .params(&params)
            .track(case["track"].as_u64().unwrap_or(0) as u32)
            .trigs(&mask(case["trigs"].as_str().unwrap_or("")));
        if let Some(error) = case["error"].as_str() {
            let result = vm.run(&inputs);
            assert_eq!(result.map_err(|e| e.name()), Err(error), "{name}");
            continue;
        }
        let expected = case["passes"].as_array();
        let count =
            expected.map_or_else(|| case["passCount"].as_u64().unwrap(), |p| p.len() as u64);
        for n in 0..count as u32 {
            let inputs = Inputs::new(n, length)
                .params(&params)
                .track(case["track"].as_u64().unwrap_or(0) as u32)
                .trigs(&mask(case["trigs"].as_str().unwrap_or("")))
                .previous(&previous);
            previous = vm.run(&inputs).unwrap();
            if let Some(want) = expected {
                assert_eq!(
                    steps(&previous, length),
                    want[n as usize].as_str().unwrap(),
                    "{name} pass {n}"
                );
            }
        }
        if let Some(want) = case["checksum"].as_u64() {
            assert_eq!(checksum(&previous, length), want, "{name}");
        }
    }
}

/// A run in steps of any size gives the same result or error as one run.
#[test]
fn a_run_does_not_depend_on_where_it_is_split() {
    let mut vm = ScriptVm::new();
    for case in table() {
        let script = case["script"].as_str().unwrap();
        let length = case["length"].as_u64().unwrap() as usize;
        vm.load(&bytecode(script)).unwrap();
        let trigs = mask(case["trigs"].as_str().unwrap_or(""));
        let previous = mask(case["previous"].as_str().unwrap_or(""));
        let inputs = Inputs::new(3, length).trigs(&trigs).previous(&previous);
        let whole = vm.run(&inputs);
        for units in [1, 7, 16] {
            vm.start(&inputs).unwrap_or_else(|e| assert_eq!(Err(e), whole));
            let split = loop {
                match vm.step(units) {
                    Ok(None) => {}
                    Ok(Some(mask)) => break Ok(mask),
                    Err(Error::Empty) if whole.is_err() => break whole,
                    Err(e) => break Err(e),
                }
            };
            assert_eq!(split, whole, "{script} {length} in steps of {units}");
        }
    }
}

#[test]
fn no_damaged_file_panics() {
    let mut vm = ScriptVm::new();
    let trigs = [0xa5; MASK_BYTES];
    let mut run = |bytes: &[u8]| {
        if vm.load(bytes).is_ok() {
            for pass in [0, 1] {
                let _ = vm.run(&Inputs::new(pass, 128).trigs(&trigs).previous(&trigs));
            }
        }
    };
    for script in ["wander", "inputs", "lists", "math"] {
        let good = bytecode(script);
        for end in 0..good.len() {
            run(&good[..end]);
        }
        for at in 0..good.len() {
            for flip in [0x01, 0x02, 0x10, 0x7f, 0x80, 0xff] {
                let mut bad = good.clone();
                bad[at] ^= flip;
                run(&bad);
            }
        }
    }
}
