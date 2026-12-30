//! Header table version 4 across the Rust reader and patchkit.wasm (integration: real packed bytes, no firmware). The real packer writes a service file with pools and
//! labels and a module with claims, key groups and a platform need; `dkheader` reads them here, and the wasm export `pk_decode_header` that the workbench uses
//! (`tests/format-v4/decode.ts`, node) decodes the SAME bytes. The two structures must be equal, so the workbench reads what the runtime reads.
//! The wasm half needs `node` and `apps/web/public/patchkit.wasm` (`patchkit:wasm`); without the wasm the test says so and checks the Rust half only.

use dkheader::{
    Claim, Group, Label, Need, PackageHeader, Resource, Table, aggregate, limit_kind, limit_src,
    name_hash, scale_src, table_size, write_table,
};
use patchkit::dkm::{Options, Provided, pack_keys};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn options(service: Option<Provided>) -> Options {
    Options {
        payloads: vec![],
        identity: None,
        display_name: None,
        interrupt: None,
        name: "test/format".into(),
        version: 0x010203,
        trace: false,
        stereo: false,
        gate: false,
        service,
    }
}

/// A service `fmt` with two pools: a profile-limited one with a label, and a cost pool that draws from the core's DSP time.
fn service_file() -> Vec<u8> {
    let slots = Resource {
        name: name_hash("slots"),
        limit: name_hash("fx_slots"),
        limit_src: limit_src::PROFILE,
        aggregate: aggregate::SUM,
        scale_src: scale_src::NONE,
        limit_kind: limit_kind::FORMAT,
        scale: 0,
        draws_owner: 0,
        draws_name: 0,
    };
    let cost = Resource {
        name: name_hash("cost"),
        limit: u32::MAX,
        limit_src: limit_src::NUMBER,
        aggregate: aggregate::MAX,
        scale_src: scale_src::PROFILE,
        limit_kind: limit_kind::PHYSICAL,
        scale: name_hash("dsp_voices"),
        draws_owner: name_hash("core"),
        draws_name: name_hash("dsp_cost"),
    };
    let provided = Provided {
        service: "fmt".into(),
        callback_order: None,
        exports: vec![],
        hooks: vec![],
        optional_hooks: vec![],
        patches: vec![],
        fills: vec![],
        dsp_fills: vec![],
        pools: vec![slots, cost],
        uses: vec![],
        labels: vec![Label {
            name: slots.name,
            text: *b"FX  ",
        }],
    };
    pack_keys(None, &[], &[], &options(Some(provided))).unwrap()
}

/// A module that claims pools of two services, provides keys of a service's kind and needs a platform capability.
fn module_file() -> Vec<u8> {
    let keys = [0x1122_3344u32, 0x5566_7788];
    let table = Table {
        platform_needs: &[Need {
            service: name_hash("core/usb-bulk"),
            min_version: 0x000f00,
            hard: true,
        }],
        claims: &[
            Claim {
                owner: name_hash("fmt"),
                resource: name_hash("slots"),
                count: 2,
            },
            Claim {
                owner: name_hash("core"),
                resource: name_hash("arena"),
                count: 4096,
            },
        ],
        groups: &[Group {
            service: name_hash("fmt"),
            kind: 1,
            keys: &keys,
        }],
        ..Table::default()
    };
    let mut reg = vec![0u8; table_size(&table)];
    write_table(&table, &mut reg).unwrap();
    pack_keys(None, &reg, &[], &options(None)).unwrap()
}

fn need(n: Need) -> Value {
    json!([n.service, n.min_version, n.hard])
}

/// The Rust reading of a packed file, in the structure of `pk_decode_header`'s `table`.
fn rust_table(file: &[u8]) -> Value {
    let d = patchkit::dkm::Dkm::parse(file).unwrap();
    let k = PackageHeader::parse(&d.register).unwrap();
    json!({
        "version": k.version(),
        "needs": k.needs().map(need).collect::<Vec<_>>(),
        "platformNeeds": k.platform_needs().map(need).collect::<Vec<_>>(),
        "claims": k.claims().map(|c| json!([c.owner, c.resource, c.count])).collect::<Vec<_>>(),
        "groups": (0..k.count(dkheader::tag::KEYS))
            .map(|g| {
                let r = k.group_ref(g).unwrap();
                json!([r.service, r.kind, r.keys.iter().collect::<Vec<_>>()])
            })
            .collect::<Vec<_>>(),
        "provides": k.provides().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
        "resources": k.resources().map(|r| json!({
            "name": r.name, "limit": r.limit, "limitSrc": r.limit_src, "aggregate": r.aggregate, "scaleSrc": r.scale_src,
            "limitKind": r.limit_kind, "scale": r.scale, "drawsOwner": r.draws_owner, "drawsName": r.draws_name,
        })).collect::<Vec<_>>(),
        "labels": k.labels().map(|l| json!([l.name, String::from_utf8(l.text.to_vec()).unwrap()])).collect::<Vec<_>>(),
        "fw": k.fw(0).map(|b| b.iter().map(|x| format!("{x:02x}")).collect::<String>()),
    })
}

fn decoded_by(mut command: Command, who: &str) -> Value {
    let out = command
        .current_dir(root())
        .output()
        .unwrap_or_else(|e| panic!("{who}: cannot run: {e}"));
    assert!(
        out.status.success(),
        "{who}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{who}: not JSON: {e}"))
}

#[test]
fn the_rust_reader_and_the_wasm_decoder_give_the_same_structure() {
    let (service, module) = (service_file(), module_file());
    let dir = std::env::temp_dir().join(format!("format-v4-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, bytes) in [("service.dks", &service), ("module.dkm", &module)] {
        std::fs::write(dir.join(name), bytes).unwrap();
    }
    let want = json!({
        "service": rust_table(&service),
        "module": rust_table(&module),
    });
    // the packer wrote what the test means it to: the structure is not empty where it matters
    assert_eq!(want["service"]["resources"].as_array().unwrap().len(), 2);
    assert_eq!(
        want["service"]["labels"],
        json!([[name_hash("slots"), "FX  "]])
    );
    assert_eq!(want["service"]["provides"][0][0], json!(name_hash("fmt")));
    assert_eq!(want["module"]["platformNeeds"].as_array().unwrap().len(), 1);
    assert_eq!(want["module"]["claims"].as_array().unwrap().len(), 2);
    assert_eq!(
        want["module"]["groups"][0][2],
        json!([0x1122_3344u32, 0x5566_7788u32])
    );

    let wasm = root().join("apps/web/public/patchkit.wasm");
    if wasm.exists() {
        let mut node = Command::new("node");
        node.arg("tests/format-v4/decode.ts").arg(&dir).arg(&wasm);
        assert_eq!(
            decoded_by(node, "patchkit.wasm"),
            want,
            "the wasm decoder differs from the Rust reader"
        );
    } else {
        patchkit::test_input::skip(&format!(
            "{} (patchkit:wasm), the wasm half",
            wasm.display()
        ));
    }
    std::fs::remove_dir_all(&dir).ok();
}
