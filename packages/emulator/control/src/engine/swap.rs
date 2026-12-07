//! A module swap (`dev.reload`): writing module code over the restored ready state, and the ready state it restores.

use super::*;

impl Engine {
    /// The image whose ready state a reload restores: the baseline kept for the running image, else the running image.
    pub(crate) fn reload_baseline(&self, current: &[u8]) -> Vec<u8> {
        match &self.reload {
            Some(r) if r.running_sha == firmware::sha256_hex(current) => r.baseline.clone(),
            _ => current.to_vec(),
        }
    }

    /// Remember that the running image is `running` and its ready state is that of `baseline`.
    pub(crate) fn note_reload(&mut self, running: &[u8], baseline: Vec<u8>) {
        self.reload = Some(ReloadState {
            running_sha: firmware::sha256_hex(running),
            baseline,
        });
    }

    /// The running image is `new_syx` now: module code was written over the restored ready state.
    pub(crate) fn swapped(&mut self, new_syx: &[u8], analysis: Analysis) {
        if let Some(l) = self.loaded.as_mut() {
            l.runtime_info = patch_runtime_info(new_syx);
            l.current = new_syx.to_vec();
            l.current_analysis = Some(analysis);
        }
    }
}
