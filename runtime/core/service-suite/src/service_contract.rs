//! `service_contract!(Fixture)`: the shared suite of a service, one `#[test]` for each case. A service writes this line in `tests/contract.rs` and a [`ServiceFixture`] in
//! `tests/fixture.rs`; the macro reads the rest from what the service declared (see `service_fixture`).
//!
//! Each test runs its case on every device of the `[targets]` of `dks/module.toml`, so a failure names the case and the device.
use crate::service_fixture::{ServiceFixture, Wiring};
use crate::service_manifest::ServiceManifest;
use crate::service_run::ServiceRun;
use dkrt_test_support::Recipe;

/// What one case did on the devices of the service: the parts that did not apply, each with the device and its reason.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// How many devices the case ran on.
    pub devices: usize,
    /// "`DEVICE`: `part`: `reason`" for each part that did not apply.
    pub not_applicable: Vec<String>,
}

impl Applied {
    /// The line the test prints: the case, the devices it ran on, and each part that did not apply by name with its reason.
    pub fn report(&self, case: &str) -> String {
        let mut out = format!(
            "suite: {case}: ran on {} device(s), {} part(s) not applicable",
            self.devices,
            self.not_applicable.len()
        );
        for n in &self.not_applicable {
            out.push_str(&format!("\n  not applicable: {n}"));
        }
        out
    }
}

/// Run the case `name` of the suite on each device of the manifest.
pub fn run_case<F: ServiceFixture, R: Recipe>(
    name: &str,
    manifest: &ServiceManifest,
    wiring: Wiring,
) -> Applied {
    let case = crate::service_cases::case::<R>(name)
        .unwrap_or_else(|| panic!("the suite has no case `{name}`"));
    let mut applied = Applied::default();
    for &device in manifest.devices() {
        let run = ServiceRun::of::<F>(manifest, device, wiring);
        case(&run);
        applied.devices += 1;
        applied.not_applicable.extend(
            run.skipped()
                .into_iter()
                .map(|n| format!("{}: {n}", run.device())),
        );
    }
    applied
}

/// The manifest of the service crate whose tests call this (`crate_dir` is its `CARGO_MANIFEST_DIR`).
pub fn manifest_of(crate_dir: &str) -> ServiceManifest {
    ServiceManifest::read(std::path::Path::new(crate_dir)).unwrap_or_else(|e| panic!("{e}"))
}

/// The one list of this suite's own cases (the contract's are `__dk_contract_cases!`), and what is made from the two lists: the `cases` of `service_cases` (`@vec`) and one `#[test]` for
/// each case, a test function needing an identifier (the entry arm). A case is added here once; it is then a test and a case of `cases`.
#[macro_export]
#[doc(hidden)]
macro_rules! __dk_case_tests {
    // the entry: the contract's names first
    ($fx:ty, $recipe:ident, $manifest:ident, $wiring:ident) => {
        $crate::__dk_contract_cases! { $crate::__dk_case_tests, @contract [$fx, $recipe, $manifest, $wiring] }
    };
    // the contract's names are here: the own names next
    (@contract $ctx:tt ; $($c:ident)*) => {
        $crate::__dk_case_tests! { @own $crate::__dk_case_tests, @each $ctx [$($c)*] }
    };
    // this suite's own cases
    (@own $($cb:ident)::+, $($pre:tt)*) => {
        $($cb)::+! { $($pre)* ;
            state_round_trip
            rows_after_stop
            unload_in_the_middle_of_its_work
            loading_what_is_loaded_changes_nothing
            removing_twice_changes_nothing
            stopping_twice_changes_nothing
            a_full_pool_refuses_by_name_and_changes_nothing
            every_pool_is_empty_after_its_modules_leave
            a_hook_that_fires_inside_a_call_never_enters_the_owner
            the_kinds_match_the_manifest
            every_knob_is_listed_once_and_found_by_its_name
            what_is_set_is_read_back
            the_range_limits_a_set
            a_refused_set_writes_nothing
            a_held_key_refuses_only_a_turn
            after_unload_the_row_is_gone
        }
    };
    // the cases of `service_cases::cases` for the recipe `$r`
    (@vec $r:ty ; $($o:ident)*) => {
        ::std::vec![$((stringify!($o), ::std::boxed::Box::new($o::<$r> as fn(&$crate::ServiceRun)) as $crate::Case)),*]
    };
    (@each [$fx:ty, $recipe:ident, $manifest:ident, $wiring:ident] [$($c:ident)*] ; $($o:ident)*) => {
        $(
            #[test]
            fn $c() {
                let applied = $crate::run_case::<$fx, $recipe>(stringify!($c), $manifest(), $wiring());
                ::std::println!("{}", applied.report(stringify!($c)));
            }
        )*
        $(
            #[test]
            fn $o() {
                let applied = $crate::run_case::<$fx, $recipe>(stringify!($o), $manifest(), $wiring());
                ::std::println!("{}", applied.report(stringify!($o)));
            }
        )*
    };
}

/// The shared suite of the service whose fixture is `$m::$fx` (`service_contract!(fixture::LfoFixture)` in `tests/contract.rs`).
///
/// The fixture module includes the service file with `service_file!()`, as `pub mod file`: the macro reads the row of its `service!` call and the guard of its owner from there,
/// and re-exports the public names of the file at the root of the test crate, where a file whose paths read `crate::glue` or `crate::DK_SVC_OWNER` finds them. A module the file
/// declares without `pub` is not reachable from there: make it `pub mod` (the file is a card file, its modules are not an API).
#[macro_export]
macro_rules! service_contract {
    ($m:ident :: $fx:ident) => {
        #[allow(unused_imports)]
        pub use $m::file::*;

        mod service_contract {
            use super::*;

            fn manifest() -> &'static $crate::ServiceManifest {
                static M: ::std::sync::OnceLock<$crate::ServiceManifest> =
                    ::std::sync::OnceLock::new();
                M.get_or_init(|| $crate::manifest_of(env!("CARGO_MANIFEST_DIR")))
            }

            /// The row and the owner's guard of the service file that `service_file!()` includes in the fixture.
            fn wiring() -> $crate::Wiring {
                $crate::Wiring {
                    row: $m::file::dk_svc_row(),
                    owner: $crate::OwnerGuard {
                        start: || {
                            $m::file::dk_svc_start().expect("start");
                        },
                        stop: $m::file::dk_svc_stop,
                        hold: |f| {
                            $m::file::DK_SVC_OWNER.run((), |_| f());
                        },
                        refused: || $m::file::DK_SVC_OWNER.refused(),
                    },
                }
            }

            struct Recipe;

            impl $crate::Recipe for Recipe {
                type P = <$m::$fx as $crate::ServiceFixture>::Service;
                const NAME: &'static str = "";
                const WORK: $crate::Work = <$m::$fx as $crate::ServiceFixture>::WORK;
                const NONE_STARTS_DIFFERENTLY: Option<&'static str> =
                    <$m::$fx as $crate::ServiceFixture>::NONE_STARTS_DIFFERENTLY;
                const VACATES_ON_DETACH: bool =
                    <$m::$fx as $crate::ServiceFixture>::VACATES_ON_DETACH;

                fn name() -> &'static str {
                    manifest().name()
                }

                fn parts(b: $crate::RowBuilder<Self::P>) -> $crate::RowBuilder<Self::P> {
                    let row = $crate::RowParts::of(wiring().row);
                    let kinds = $crate::row_kinds(wiring().row);
                    $crate::__dk_adopt_parts!(Self::P, b, row, kinds)
                }

                fn change_state(p: &mut Self::P) -> bool {
                    <$m::$fx as $crate::ServiceFixture>::change_state(p)
                }
            }

            $crate::__dk_case_tests!($m::$fx, Recipe, manifest, wiring);
        }
    };
    ($($other:tt)*) => {
        ::core::compile_error!(
            "service_contract! takes the fixture as `module::Fixture`, as in `service_contract!(fixture::LfoFixture);`, with `mod fixture;` above it. The fixture includes the service file with `service_file!();`"
        );
    };
}
