//! `service_contract!(Fixture)`: the shared suite of a service, one `#[test]` for each case. A service writes this line in `tests/contract.rs` and a [`ServiceFixture`] in
//! `tests/fixture.rs`; the macro reads the rest from what the service declared (see `service_fixture`).
//!
//! Each test runs its case on every device of the `[targets]` of `dks/module.toml`, so a failure names the case and the device.
use crate::service_fixture::ServiceFixture;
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
pub fn run_case<F: ServiceFixture, R: Recipe>(name: &str, manifest: &ServiceManifest) -> Applied {
    let case = crate::service_cases::case::<R>(name)
        .unwrap_or_else(|| panic!("the suite has no case `{name}`"));
    let mut applied = Applied::default();
    for &device in manifest.devices() {
        let run = ServiceRun::of::<F>(manifest, device);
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

#[macro_export]
#[doc(hidden)]
macro_rules! __dk_case_tests {
    ([$fx:ty, $recipe:ident, $manifest:ident] $($case:ident)*) => {
        $(
            #[test]
            fn $case() {
                let applied = $crate::run_case::<$fx, $recipe>(stringify!($case), $manifest());
                ::std::println!("{}", applied.report(stringify!($case)));
            }
        )*
    };
}

/// The shared suite of the service whose fixture is `$fx`.
///
/// `service_contract!(fixture::Fx)` is for a service file that names nothing of the crate root. A file whose paths read `crate::glue`, `crate::DK_SVC_OWNER` (the `service!` call
/// makes that one) needs those names at the root of the test crate: `service_contract!(fixture::Fx, file)` re-exports the public names of `fixture::file`, the service file the
/// fixture includes with `#[path = "../dks/src/lib.rs"] pub mod file;`, so that the file compiles as it does in its own crate. A module the file declares without `pub` is not
/// reachable from there: make it `pub mod` (the file is a card file, its modules are not an API).
#[macro_export]
macro_rules! service_contract {
    ($m:ident :: $fx:ident, file) => {
        #[allow(unused_imports)]
        pub use $m::file::*;
        $crate::service_contract!($m::$fx);
    };
    ($fx:ty) => {
        mod service_contract {
            use super::*;

            fn manifest() -> &'static $crate::ServiceManifest {
                static M: ::std::sync::OnceLock<$crate::ServiceManifest> =
                    ::std::sync::OnceLock::new();
                M.get_or_init(|| $crate::manifest_of(env!("CARGO_MANIFEST_DIR")))
            }

            struct Recipe;

            impl $crate::Recipe for Recipe {
                type P = <$fx as $crate::ServiceFixture>::Service;
                const NAME: &'static str = "";
                const NONE_STARTS_DIFFERENTLY: Option<&'static str> =
                    <$fx as $crate::ServiceFixture>::NONE_STARTS_DIFFERENTLY;
                const VACATES_ON_DETACH: bool = <$fx as $crate::ServiceFixture>::VACATES_ON_DETACH;

                fn name() -> &'static str {
                    manifest().name()
                }

                fn parts(b: $crate::RowBuilder<Self::P>) -> $crate::RowBuilder<Self::P> {
                    let row = $crate::RowParts::of(<$fx as $crate::ServiceFixture>::row());
                    let kinds = $crate::row_kinds(<$fx as $crate::ServiceFixture>::row());
                    $crate::__dk_adopt_parts!(Self::P, b, row, kinds)
                }

                fn change_state(p: &mut Self::P) -> bool {
                    <$fx as $crate::ServiceFixture>::change_state(p)
                }
            }

            $crate::__dk_cases!(__dk_case_tests $fx, Recipe, manifest);
        }
    };
}
