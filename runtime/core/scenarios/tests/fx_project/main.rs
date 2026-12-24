//! fx and the real project service together (docs/design/digikit-project.md section 9). Each is tested against a fake of the other elsewhere (`tests/project_part.rs` here, `tests/service/record_part.rs` of the
//! project service); this joins the two owners over the fake store and the fake kits.
// the project tests' helpers are included whole: a case here uses some of them
#![allow(dead_code)]
#[path = "../../../../../services/project/tests/service/fake.rs"]
mod fake;
#[path = "../../../../../services/project/tests/service/files.rs"]
mod files;
#[path = "../../../../../services/fx/tests/fixture/mod.rs"]
mod fixture;
#[path = "../../../../../services/project/tests/service/rig.rs"]
mod rig;
mod seam;
pub(crate) use fake::*;
pub(crate) use files::*;
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
pub(crate) use rig::*;

mod cases;
