//! [`Device`]: what a request is carried out on: the declarations of the loaded modules, the services that own rows and the firmware.
use crate::declarations::Declarations;
use crate::stored_value::ParameterFirmware;
use crate::stores::Stores;

/// The three a request reads and writes. It keeps nothing of them.
pub struct Device<'a, D: Declarations, F: ParameterFirmware> {
    pub(crate) declarations: &'a D,
    pub(crate) stores: &'a Stores,
    pub(crate) firmware: &'a F,
}

impl<'a, D: Declarations, F: ParameterFirmware> Device<'a, D, F> {
    pub fn new(declarations: &'a D, stores: &'a Stores, firmware: &'a F) -> Self {
        Device {
            declarations,
            stores,
            firmware,
        }
    }
}
