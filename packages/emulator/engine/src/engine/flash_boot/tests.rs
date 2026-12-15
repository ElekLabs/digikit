use std::path::Path;

use super::*;

#[test]
#[ignore = "requires DT2 1.17 and DN2 1.12 firmware"]
fn guest_flash_receipt_identifies_the_sealed_container_and_its_boot_image() {
    let firmware_dir = std::env::var_os("DIGI_FIRMWARE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../firmware"));
    for filename in ["Digitakt_II_OS1.17.syx", "Digitone_II_OS1.12.syx"] {
        let stock = std::fs::read(firmware_dir.join(filename)).unwrap();
        let mut flash = patchkit_apply::flash::container_of(&stock).unwrap();
        let container_sha256 = firmware::sha256_hex(&flash);
        flash.extend(std::iter::repeat_n(0xff, 0x10000));
        let (image, boot) = FlashBoot::read(&flash, &stock, 13).unwrap();
        assert_eq!(image, stock);
        assert_eq!(
            boot.receipt(),
            json!({
                "from_epoch": 13,
                "container_sha256": container_sha256,
                "syx_sha256": firmware::sha256_hex(&stock),
            })
        );
        flash[0x400] ^= 1;
        assert!(FlashBoot::read(&flash, &stock, 14).is_err());
    }
}
