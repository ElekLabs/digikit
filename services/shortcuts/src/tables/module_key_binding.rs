//! `ModuleKeyBinding`: one default key binding as the module declares it in `dk_module_bindings` (a key source): the hash of the action's name, the hold key and the press key or group.

#[derive(Clone, Copy)]
pub struct ModuleKeyBinding {
    action: u32,
    hold: u16,
    press: u16,
}

impl ModuleKeyBinding {
    pub fn new(action: u32, hold: u16, press: u16) -> ModuleKeyBinding {
        ModuleKeyBinding {
            action,
            hold,
            press,
        }
    }

    /// The hash of the action's id.
    pub fn action(&self) -> u32 {
        self.action
    }

    pub fn hold(&self) -> u16 {
        self.hold
    }

    pub fn press(&self) -> u16 {
        self.press
    }
}
