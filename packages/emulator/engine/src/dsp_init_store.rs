//! The stored initialised DSP states (`sharc_peer::dsp_init`) as files of the host's snapshot store.

use sharc_peer::dsp_init::DspInitStore;

use crate::stored_files::StoredFiles;

impl DspInitStore for StoredFiles {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        StoredFiles::read(self, name)
    }

    fn publish(&self, name: &str, data: &[u8]) -> Result<(), String> {
        StoredFiles::publish(self, name, data)
    }

    fn used(&self, name: &str) {
        StoredFiles::used(self, name);
    }
}
