//! The guest flash that installed the current image: the container, its boot image and the receipt for it.

use super::*;

/// Identity of an image recovered from guest-programmed flash and installed by a soft reset.
pub(crate) struct FlashBoot {
    pub(crate) from_epoch: u64,
    pub(crate) container_sha256: String,
    pub(crate) syx_sha256: String,
}

impl FlashBoot {
    pub(crate) fn read(
        flash: &[u8],
        like: &[u8],
        from_epoch: u64,
    ) -> patchkit::error::Result<(Vec<u8>, Self)> {
        let image = patchkit::flash::image_from_flash(flash, like)?;
        // This is the container just validated and reconstructed from flash, without the erased tail.
        let container = patchkit::flash::container_of(&image)?;
        let boot = Self {
            from_epoch,
            container_sha256: firmware::sha256_hex(&container),
            syx_sha256: firmware::sha256_hex(&image),
        };
        Ok((image, boot))
    }

    pub(in crate::engine) fn receipt(&self) -> Value {
        json!({
            "from_epoch": self.from_epoch,
            "container_sha256": self.container_sha256,
            "syx_sha256": self.syx_sha256,
        })
    }
}

impl Engine {
    pub(crate) fn install_flash_boot(&mut self, boot: Option<FlashBoot>) {
        if let (Some(boot), Some(loaded)) = (boot, &self.loaded)
            && boot.syx_sha256 == firmware::sha256_hex(&loaded.current)
        {
            self.flash_boot = Some(boot);
        }
    }
}

#[cfg(test)]
mod tests;
