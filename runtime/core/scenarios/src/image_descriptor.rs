use dkrt_tables::TableDesc;

/// The descriptor of table `name` as `patchkit apply` flashed it into the image of `device` (`dist/bytes/images/<device>/set-device.tables.json`, written by `patchkit:device-images`),
/// parsed by the runtime's own `TableDesc::parse`. `None`, with a note, when the image was not made (no firmware here): the scenario that wants it does not run.
pub fn descriptor(device: &str, name: &str) -> Option<TableDesc> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../../dist/bytes/images/{device}/set-device.tables.json"
    ));
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!(
            "SKIP {device} {name}: {} is not here (pnpm nx:pilot run patchkit:device-images)",
            path.display()
        );
        return None;
    };
    // the plan's own output: each table is `{"name":"..","hash":..,"owner":"..","addr":..,"desc_hex":"..",...`
    let from = text.find(&format!("\"name\":\"{name}\""))?;
    let rest = &text[from..];
    let hex = rest.split_once("\"desc_hex\":\"")?.1.split('"').next()?;
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    Some(
        TableDesc::parse(&bytes[..32], &bytes[32..])
            .expect("the runtime parses the descriptor patchkit wrote"),
    )
}
