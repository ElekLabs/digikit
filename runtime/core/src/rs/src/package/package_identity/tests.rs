use super::PackageIdentity;

/// The host decoder reads the same file (`tests/fixtures/protocol/modules-reply-identity.json`): a reply with no record, asked for the identity.
/// `UPDATE_GOLDENS=1` writes it again.
#[test]
fn the_identity_after_an_empty_page_is_the_fixture_the_host_decoder_reads() {
    let mut reply = std::vec![0u8; 18];
    let mut identity = [0u8; PackageIdentity::BYTES];
    PackageIdentity::new(0x0001_0203, 0xd18b_84d6, 0x0005_000d).write(&mut identity);
    reply.extend_from_slice(&identity);
    let hex: std::string::String = reply.iter().map(|b| std::format!("{b:02x}")).collect();
    let want = std::format!(
        "{{\n  \"body\": \"{hex}\",\n  \"identity\": {{ \"runtime\": 66051, \"svcAbi\": 3515581654, \"table\": {{ \"major\": 5, \"minor\": 13 }} }}\n}}\n"
    );
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../tests/fixtures/protocol/modules-reply-identity.json");
    if std::env::var_os("UPDATE_GOLDENS").is_some() {
        std::fs::write(&path, &want).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&path).expect(
            "tests/fixtures/protocol/modules-reply-identity.json (UPDATE_GOLDENS=1 writes it)"
        ),
        want
    );
}
