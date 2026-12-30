use super::*;
use core::mem::{offset_of, size_of};

/// A file packed for this runtime's MINOR (a file with a runtime fact carries at least `x.y.0`) is refused by the runtime of the MINOR before it, with a version
/// refusal. A change of the table encoding is not carried by this word: it bumps the header `format`, which every loader checks first (`image::head`), so a file of a
/// new encoding never reaches an older loader's parser, whatever its word 0x30.
#[test]
fn a_file_of_this_minor_is_refused_by_the_runtime_of_the_previous_minor() {
    let file = RUNTIME_VERSION & !255;
    assert!(runtime_accepts(file));
    assert!(!accepts_on(RUNTIME_VERSION - 0x100, file));
    assert!(!accepts_on(RUNTIME_VERSION - 0x100 | 255, file));
    assert!(accepts_on(RUNTIME_VERSION, file | FLAG_TRACE));
}

/// A service-only file (word 0x30 = 0) has no runtime API to meet: whatever MINOR or MAJOR the runtime is, the version rule accepts it. Its format is the loader's other gate
/// (`image::head`), so the zero word never lets a file of another encoding through.
#[test]
fn a_service_only_file_with_the_zero_word_is_accepted_by_every_runtime_minor() {
    for runtime in [0x000e00, 0x001100, RUNTIME_VERSION, 0x010000] {
        assert!(accepts_on(runtime, 0), "runtime {runtime:#x}");
        assert!(
            accepts_on(runtime, FLAG_TRACE),
            "runtime {runtime:#x}, traced"
        );
    }
}

/// A file that carries the processor part declares 0.14.1: the runtime 0.14.0, whose header parser refuses the unknown tag, answers with a
/// version refusal, and 0.14.1 loads it. A file without the part stays at 0.14.0 and loads on both.
#[test]
fn the_processor_part_file_is_refused_by_0_14_0_and_loaded_by_0_14_1() {
    const V0_14_0: u32 = 0x000e00;
    const V0_14_1: u32 = 0x000e01;
    assert!(!accepts_on(V0_14_0, V0_14_1));
    assert!(accepts_on(V0_14_1, V0_14_1 | FLAG_TRACE));
    assert!(accepts_on(V0_14_0, V0_14_0));
    assert!(accepts_on(V0_14_1, V0_14_0));
}

/// The package's view is the resident state with the arena words opaque: every field at the same offset, the whole the same size.
#[test]
fn the_package_view_is_the_state_layout() {
    assert_eq!(size_of::<ArenaBook>(), size_of::<ArenaWords>());
    assert_eq!(size_of::<State>(), size_of::<PackageState>());
    assert_eq!(offset_of!(State, magic), offset_of!(PackageState, magic));
    assert_eq!(
        offset_of!(State, tick_calls),
        offset_of!(PackageState, tick_calls)
    );
    assert_eq!(offset_of!(State, arena), offset_of!(PackageState, arena));
    assert_eq!(
        offset_of!(State, log_next),
        offset_of!(PackageState, log_next)
    );
    assert_eq!(offset_of!(State, log), offset_of!(PackageState, log));
    assert_eq!(
        offset_of!(State, package_bytes),
        offset_of!(PackageState, package_bytes)
    );
}

/// The arena words that the health proof of patchkit reads stay where they were: after the six words, `free_head`, `lo`, `hi`.
#[test]
fn the_arena_words_keep_their_offsets() {
    assert_eq!(offset_of!(State, arena), 24);
    assert_eq!(offset_of!(ArenaBook, lo), 4);
    assert_eq!(offset_of!(ArenaBook, hi), 8);
}
