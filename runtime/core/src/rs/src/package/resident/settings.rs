//! The resident core's settings slots. They write the card's record, so a caller shows the record's adapter, which only `package::settings` can make.
use super::table;
use crate::package::settings::ResidentRecord;
use dkrt_abi::resident::SettingsFns;

#[inline(always)]
pub(crate) fn slots(_record: &ResidentRecord) -> &'static SettingsFns {
    &table().settings
}
