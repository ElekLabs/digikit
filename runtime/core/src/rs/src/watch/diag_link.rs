//! The DSP's diagnostics as the runtime reaches them: the optional `dl_diag` function of `core/dsp-link`, behind a trait so the watch runs over a fake.
use dkrt_sdk::fault::DIAG_WORDS;

extern "C" {
    /// `core/dsp-link`'s diagnostics: `int dl_diag(u32 *out, u32 n)` writes up to `n` words and returns how many (negative: none). It resolves to 0
    /// when the image has no such function (`[object] optional`).
    fn dl_diag();
}

/// Where the diagnostics block comes from.
pub(crate) trait DiagLink {
    /// Is there a diagnostics function in the image at all?
    fn is_present(&self) -> bool;
    /// Fill `buf` with the words of the newest reply; how many words (0: none).
    fn read(&self, buf: &mut [u32; DIAG_WORDS]) -> usize;
}

/// The diagnostics of the firmware image.
pub(crate) struct FirmwareDiagLink;

impl DiagLink for FirmwareDiagLink {
    fn is_present(&self) -> bool {
        core::hint::black_box(dl_diag as usize) != 0
    }

    fn read(&self, buf: &mut [u32; DIAG_WORDS]) -> usize {
        // SAFETY: only called when `is_present`; the function takes a buffer of `DIAG_WORDS` words.
        unsafe {
            let f: unsafe extern "C" fn(*mut u32, u32) -> i32 =
                dkrt_abi::dev_fn!(dkrt_abi::dev_addr::DevAddr::of_code(dl_diag as *const ()).get());
            let r = f(buf.as_mut_ptr(), DIAG_WORDS as u32);
            if r <= 0 {
                return 0;
            }
            (r as usize).min(DIAG_WORDS)
        }
    }
}
