//! What a fixture says of the parameters of its module `a` (`ServiceFixture::parameters`): what the store must state and the firmware limits to.
use dkrt_abi::binding::TargetId;

/// One parameter as the module declares it.
#[derive(Clone, Copy, Debug)]
pub struct Declared {
    pub id: TargetId,
    /// One value for the kit (an effect's knob), not one for each track.
    pub kit: bool,
    pub min: i32,
    pub max: i32,
}
