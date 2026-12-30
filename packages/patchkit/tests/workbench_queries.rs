//! The contract of every module's Workbench queries: the generator takes its schema, which holds the request, reply and struct sizes within the limits (`budget`), and the
//! generated calls, compiled for the host, do the same for each: the table holds the methods 1 to the number of methods, a request that does not decode is refused with
//! `DK_E_FORMAT` and reaches no handler (so it changes nothing), and an empty one reaches its handler. The modules are found by their folder, so a new one is taken without
//! a change here. An unknown method and a request too long for the command are the runtime's (package/module_ui).

use patchkit::build::wire::Queries;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect()
}

/// A handler for each prototype of the header, which counts its calls, and the walk over the table.
fn driver(header: &str) -> String {
    let mut c = String::from("#include <dk/core/status.h>\n#include \"q.h\"\nstatic int calls;\n");
    for line in header.lines() {
        if let Some(prototype) = line
            .strip_suffix(';')
            .filter(|l| l.starts_with("int32_t ") && l.contains("(dk_module_ctx *ctx,"))
        {
            writeln!(
                c,
                "{prototype} {{ (void)ctx; (void)request; (void)reply; calls++; return DK_E_BUSY; }}"
            )
            .unwrap();
        }
    }
    c.push_str(
        r#"
int main(void) {
    /* field 1 as a number, cut off before the number */
    static const uint8_t cut[1] = {0x08};
    static uint8_t out[4096];
    for (uint32_t i = 0; i < DK_WORKBENCH_QUERY_COUNT; i++) {
        const dk_workbench_query *q = &dk_workbench_queries[i];
        uint32_t len = sizeof out;
        if (q->method != i + 1)
            return 1;
        calls = 0;
        if (q->call(0, cut, sizeof cut, out, &len) != DK_E_FORMAT || calls != 0 || len != sizeof out)
            return 2;
        if (q->call(0, cut, 0, out, &len) != DK_E_BUSY || calls != 1)
            return 3;
    }
    return 0;
}
"#,
    );
    c
}

#[test]
fn every_module_with_queries_refuses_a_request_it_cannot_read() {
    let shipped = folders(&root().join("modules"))
        .into_iter()
        .flat_map(|kind| folders(&kind))
        .flat_map(|author| folders(&author));
    let fixtures = folders(&root().join("tests/fixtures/modules"));
    let mut found = 0;
    for module in shipped.chain(fixtures) {
        let read = Queries::read(&root(), &module);
        let Some(queries) = read.unwrap_or_else(|e| panic!("{e}")) else {
            continue;
        };
        found += 1;
        let who = module.display();
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("workbench_queries.h"), queries.header()).unwrap();
        std::fs::write(dir.path().join("q.h"), "#include \"workbench_queries.h\"\n").unwrap();
        std::fs::write(dir.path().join("queries.c"), queries.source()).unwrap();
        std::fs::write(dir.path().join("driver.c"), driver(queries.header())).unwrap();
        let exe = dir.path().join("driver");
        let build = Command::new("cc")
            .args([
                "-std=c11",
                "-Wall",
                "-Wextra",
                "-Werror",
                // the codec of a message that goes one way has the other half too
                "-Wno-unused-function",
                "-I",
            ])
            .arg(dir.path())
            .arg("-I")
            .arg(root().join("sdk/include"))
            .arg("-o")
            .arg(&exe)
            .arg(dir.path().join("queries.c"))
            .arg(dir.path().join("driver.c"))
            .arg(root().join("sdk/src/wire/wire.c"))
            .output()
            .expect("this test needs a host C compiler named cc on PATH");
        assert!(
            build.status.success(),
            "{who}: {}",
            String::from_utf8_lossy(&build.stderr)
        );
        let status = Command::new(&exe).status().unwrap();
        assert_eq!(status.code(), Some(0), "{who}");
    }
    assert!(found > 0, "no module with workbench/*.proto was found");
}
