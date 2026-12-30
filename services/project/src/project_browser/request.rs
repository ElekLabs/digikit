//! What a call of the Project Manager asks for, when it asks for more than a slot.

/// `dk_project_settings`: the page of the saved settings of `module` in project `slot` from entry `cursor` on, for the project whose write counter the caller saw as `version`.
#[derive(Clone, Copy)]
pub struct SettingsRequest<'a> {
    pub slot: u32,
    pub module: &'a [u8],
    pub version: u32,
    pub cursor: u32,
}

/// `dk_project_read`: the raw bytes of project `slot` from `offset` on, for the project whose write counter the caller saw as `version`.
#[derive(Clone, Copy)]
pub struct ReadRequest {
    pub slot: u32,
    pub version: u32,
    pub offset: u32,
}
