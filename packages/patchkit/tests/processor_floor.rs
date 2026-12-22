//! The runtime a packed file needs when it carries the processor part (`PART_PROCESSOR`): an older header parser refuses the unknown tag,
//! so the file declares `[runtime] processor_part` and meets a version refusal first. A file without the part keeps the MINOR floor.

use patchkit::dkm;
mod common;

/// A ColdFire object with its ISA check record, as `patchkit build` leaves it.
fn built_object() -> patchkit::dko::Dko {
    let m = common::library::module(
        "t/obj",
        "",
        "[[object]]\npath = \"x.json\"\nplace = \"cf.expansion\"\n",
        Some(common::library::packable_obj()),
    );
    let mut o = m.objects.into_iter().find(|o| o.arch == "cf").unwrap();
    o.stamp_isa();
    o
}

const RUNTIME_WORD: usize = 0x30;

fn opts() -> dkm::Options {
    dkm::Options {
        name: "test/x".into(),
        version: 0x010203,
        trace: false,
        stereo: false,
        gate: false,
        service: None,
        payloads: vec![],
        identity: None,
    }
}

fn needed(file: &[u8]) -> u32 {
    u32::from_be_bytes(file[RUNTIME_WORD..RUNTIME_WORD + 4].try_into().unwrap()) & !(1 << 31)
}

#[test]
fn a_file_with_the_processor_part_needs_the_patch_that_knows_it() {
    let plain = &built_object();
    let minor = patchkit::sdkgen::minor_runtime();
    let floor = patchkit::sdkgen::processor_part_runtime();
    // the part's floor moves to the new MINOR at a MINOR bump (sdkgen refuses another) and is above its first version only after a PATCH that adds a part
    assert!(
        floor >= minor,
        "the part's floor is not below the MINOR's first version"
    );
    assert_eq!(needed(&dkm::pack(plain, &opts()).unwrap()), minor);

    let mut with = plain.clone();
    let mut part = with.sections[0].clone();
    part.name = ".rodata._RNvCs0_9some_crate16DK_SVC_PROCESSOR".into();
    part.kind = "rodata".into();
    with.sections.push(part);
    with.stamp_isa(); // the part is an edit of the built object: its ISA record is for the bytes it holds now
    assert_eq!(needed(&dkm::pack(&with, &opts()).unwrap()), floor);
}

#[test]
fn a_file_with_the_command_part_needs_the_patch_that_knows_it() {
    let plain = &built_object();
    let floor = patchkit::sdkgen::command_part_runtime();
    assert!(
        floor > patchkit::sdkgen::minor_runtime(),
        "the command part came with a PATCH"
    );
    assert_eq!(
        needed(&dkm::pack(plain, &opts()).unwrap()),
        patchkit::sdkgen::minor_runtime()
    );

    let mut with = plain.clone();
    let mut part = with.sections[0].clone();
    part.name = ".rodata._RNvCs0_9some_crate14DK_SVC_COMMAND".into();
    part.kind = "rodata".into();
    with.sections.push(part);
    with.stamp_isa();
    assert_eq!(needed(&dkm::pack(&with, &opts()).unwrap()), floor);
}
