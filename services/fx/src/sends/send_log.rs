//! The error entry of the send amounts and cells in the device log (`MOD_LOG`): 16 characters of text and one value.
use dkrt_abi::core_api::CoreApi;
use dkrt_sdk::logk;

/// The words of a text, built at compile time.
pub(crate) const fn words(text: &[u8; 16]) -> [u32; 4] {
    let mut out = [0; 4];
    let mut i = 0;
    while i < 16 {
        out[i / 4] = out[i / 4] << 8 | text[i] as u32;
        i += 1;
    }
    out
}

/// `source` is the module byte of the effect the entry is about.
///
/// # Safety
/// UI task only.
#[inline(never)]
pub(crate) unsafe fn send_error<C: CoreApi>(core: &C, source: u8, text: &[u32; 4], value: u32) {
    core.log(
        logk::MOD_LOG,
        logk::F_ERROR | (source as u16) << logk::SOURCE_SHIFT,
        [text[0], text[1], text[2], text[3], value],
    );
}
