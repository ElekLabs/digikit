//! The platform tables of the built images (docs/plans/extensibility.md, section 3.3 and the exit proof of Phase 1): the descriptors `patchkit apply` flashed, bound by the runtime's own
//! parser over the bytes of the image (`set-device.tables.json`: each descriptor, its columns and the image bytes the columns span), and a fill and vacate of every row of every table through the
//! runtime's table verbs, which leaves each row byte-equal to the vacant row of the image. The columns of a table whose fill and vacate are functions of the image (`lfo_waves`) are
//! ColdFire code: the host binds and reads their descriptor and does not run them.
//!
//! What each table is, its rows and its vacant row come from `devices/*.toml` and the modules' `[[table]]` declarations; this file knows only the shape of a descriptor.

use super::repo;
use crate::package::tables::{assemble, read_image, BeMem};
use dkrt_abi::mem::FwMem;
use dkrt_abi::package::PackageId;
use dkrt_tables::{Row, TableCall};

const SERVICE: PackageId = PackageId(dkrt_abi::PROVIDER_BASE as u8);
const MODULE: PackageId = PackageId(0);

struct Column {
    base: u32,
    stride: u32,
    vacant_row: Option<i32>,
    span_addr: u32,
    span: Vec<u8>,
}

struct Table {
    name: String,
    hash: u32,
    addr: u32,
    desc: Vec<u8>,
    state: u32,
    capacity: u32,
    first: u32,
    columns: Vec<Column>,
}

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

/// The tables of `<device>/set-device.tables.json`, or none (with a note) when the image was not made.
fn tables_of(dev: &str) -> Option<Vec<Table>> {
    let path = repo().join(format!("dist/bytes/images/{dev}/set-device.tables.json"));
    let Ok(text) = std::fs::read_to_string(&path) else {
        eprintln!(
            "SKIP {dev}: {} is not here (pnpm nx:pilot run patchkit:device-images)",
            path.display()
        );
        return None;
    };
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    Some(
        json.as_array()
            .unwrap()
            .iter()
            .map(|t| Table {
                name: t["name"].as_str().unwrap().into(),
                hash: t["hash"].as_u64().unwrap() as u32,
                addr: t["addr"].as_u64().unwrap() as u32,
                desc: unhex(t["desc_hex"].as_str().unwrap()),
                state: t["state"].as_u64().unwrap() as u32,
                capacity: t["capacity"].as_u64().unwrap() as u32,
                first: t["first"].as_u64().unwrap() as u32,
                columns: t["columns"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| Column {
                        base: c["base"].as_u64().unwrap() as u32,
                        stride: c["stride"].as_u64().unwrap() as u32,
                        vacant_row: c["vacant_row"].as_i64().map(|v| v as i32),
                        span_addr: c["span_addr"].as_u64().unwrap() as u32,
                        span: unhex(c["span_hex"].as_str().unwrap()),
                    })
                    .collect(),
            })
            .collect(),
    )
}

/// The words of the data entry `name` of `<device>/set-device.info`.
fn info_words(dev: &str, name: &str) -> Vec<u32> {
    let text =
        std::fs::read_to_string(repo().join(format!("dist/bytes/images/{dev}/set-device.info")))
            .unwrap();
    text.lines()
        .map(|l| l.split(' ').collect::<Vec<_>>())
        .find(|w| w[0] == name)
        .map(|w| {
            w[4..]
                .iter()
                .map(|x| u32::from_str_radix(x, 16).unwrap())
                .collect()
        })
        .unwrap_or_else(|| panic!("{dev}: no info entry {name}"))
}

/// The image's memory the tables touch, big endian at its device addresses: the descriptors, the zeroed row-state reserves and the bytes the columns span. A byte two spans hold
/// is one byte (they must agree).
fn image_memory(tables: &[Table]) -> BeMem {
    let mem = BeMem::new();
    let mut seen: std::collections::BTreeMap<u32, u8> = std::collections::BTreeMap::new();
    let mut put = |at: u32, data: &[u8]| {
        for (i, b) in data.iter().enumerate() {
            let old = seen.insert(at + i as u32, *b);
            assert!(
                old.is_none_or(|o| o == *b),
                "two spans disagree at {:#x}",
                at + i as u32
            );
        }
        mem.load(at, data);
    };
    for t in tables {
        put(t.addr, &t.desc);
        for c in &t.columns {
            put(c.span_addr, &c.span);
        }
    }
    mem
}

fn rows(_: u32, n: usize) -> &'static mut [Row] {
    Box::leak(vec![Row::FREE; n].into_boxed_slice())
}

struct NoModules;
impl crate::package::tables::ModuleMemory for NoModules {
    fn holds(&self, _: u32) -> bool {
        false
    }
}

struct NoMask;
impl crate::package::tables::IrqMask for NoMask {
    fn mask(&self) -> u32 {
        0
    }
    fn restore(&self, _: u32) {}
}

fn row_bytes(mem: &BeMem, a: u32, n: u32) -> Vec<u8> {
    mem.read(a, n)
}

/// The devices that have a built image (`dist/bytes/images/<id>/`), in id order.
fn built_devices() -> Vec<String> {
    let mut ids: Vec<String> = std::fs::read_dir(repo().join("dist/bytes/images"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("set-device.tables.json").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    ids.sort();
    ids
}

/// The device file (`devices/*.toml`) whose `[device] short` is `dev`.
fn device_file(dev: &str) -> toml::Table {
    for entry in std::fs::read_dir(repo().join("devices")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|x| x != "toml") {
            continue;
        }
        let t: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        if t.get("device")
            .and_then(|d| d.get("short"))
            .and_then(|v| v.as_str())
            == Some(dev)
        {
            return t;
        }
    }
    panic!("no device file for {dev}");
}

/// What each device's image carries, from its device file: the rows of the platform tables are `[limits]` (`key_subscribers`, `machine_type_rows`, `lfo_waves`, `page_rows`, `send_rows`),
/// the machine parameter rows are `[limits] param_rows` or the `[rows] reservation` of a device that reserves its own, and a table of a count of zero is not built. The effects'
/// parameter rows (`fx_param_rows`) are a block of the parameter table of a device that has send rows: the count is the module's, so only its presence is expected.
fn expected(dev: &str) -> Vec<(&'static str, Option<u32>)> {
    let file = device_file(dev);
    let limits = file["limits"].as_table().unwrap();
    let limit = |k: &str| limits.get(k).and_then(|v| v.as_integer()).unwrap_or(0) as u32;
    let reserved = file
        .get("rows")
        .and_then(|r| r.get("reservation"))
        .and_then(|r| r.get("param_rows"))
        .and_then(|v| v.as_integer())
        .map(|n| n as u32);
    let machine_params = reserved.unwrap_or(limit("param_rows"));
    let mut want = vec![
        ("key_subscribers", Some(limit("key_subscribers"))),
        ("machine_types", Some(limit("machine_type_rows"))),
        ("machine_param_rows", Some(machine_params)),
    ];
    for (name, rows) in [
        ("lfo_waves", limit("lfo_waves")),
        ("page_rows", limit("page_rows")),
        ("send_param_rows", limit("send_rows")),
    ] {
        if rows > 0 {
            want.push((name, Some(rows)));
        }
    }
    if limit("send_rows") > 0 {
        want.push(("fx_param_rows", None));
    }
    want
}

#[test]
fn every_descriptor_of_a_built_image_binds_and_a_fill_then_vacate_leaves_each_row_as_its_vacant_row(
) {
    let mut checked = 0;
    for dev in built_devices() {
        let dev = dev.as_str();
        let Some(tables) = tables_of(dev) else {
            continue;
        };
        let mut have: Vec<(&str, u32)> = tables
            .iter()
            .map(|t| (t.name.as_str(), t.capacity))
            .collect();
        have.sort();
        let mut want = expected(dev);
        want.sort();
        assert_eq!(
            have.iter().map(|h| h.0).collect::<Vec<_>>(),
            want.iter().map(|w| w.0).collect::<Vec<_>>(),
            "{dev}: the tables of the image"
        );
        for ((name, rows), (_, pinned)) in have.iter().zip(&want) {
            match pinned {
                Some(n) => assert_eq!(rows, n, "{dev} {name}: the rows of the table"),
                None => assert!(*rows > 0, "{dev} {name}: the table has rows"),
            }
        }
        let mem = image_memory(&tables);
        let entry = info_words(dev, "tables");
        assert_eq!(
            entry[0] as usize,
            tables.len(),
            "{dev}: the tables entry counts them"
        );
        // the runtime's own parser and binder, over the image's bytes
        let image = unsafe { read_image(&mem, entry.as_ptr(), rows) }
            .unwrap_or_else(|e| panic!("{dev}: {e:?}"));
        for (read, flashed) in image.iter().flatten().zip(&tables) {
            assert_eq!(read.desc.name(), flashed.hash, "{dev} {}", flashed.name);
            assert_eq!(
                read.desc.capacity() as u32,
                flashed.capacity,
                "{dev} {}",
                flashed.name
            );
            assert_eq!(read.desc.first() as u32, flashed.first);
            assert_eq!(read.desc.columns() as usize, flashed.columns.len());
            assert_eq!(read.rows.len() as u32, flashed.capacity);
        }
        let mut up = assemble(image.into_iter().flatten(), &mem, NoModules, NoMask)
            .unwrap_or_else(|e| panic!("{dev}: {e:?}"));
        for flashed in &tables {
            up.begin_start(SERVICE);
            let h = up.call(TableCall::Open { name: flashed.hash });
            up.end_start();
            assert!(h >= 0, "{dev} {}: open {h}", flashed.name);
            if flashed.name == "lfo_waves" {
                // the platform's own functions are ColdFire code: bound, not run
                continue;
            }
            let h = h as u32;
            let width: u32 = flashed.columns.iter().map(|c| c.stride).sum();
            let vacant: Vec<Vec<u8>> = flashed
                .columns
                .iter()
                .map(|c| match c.vacant_row {
                    Some(v) => row_bytes(
                        &mem,
                        (c.base as i64 + v as i64 * c.stride as i64) as u32,
                        c.stride,
                    ),
                    None => vec![0; c.stride as usize],
                })
                .collect();
            for r in 0..flashed.capacity {
                let row: Vec<u8> = (0..width).map(|i| (0x11 + r * 7 + i) as u8 | 1).collect();
                let at = up.call(TableCall::Add {
                    handle: h,
                    consumer: MODULE.0 + 1,
                    key: 100 + r,
                    row: &row,
                });
                assert_eq!(
                    at,
                    (flashed.first + r) as i32,
                    "{dev} {}: row {r}",
                    flashed.name
                );
                let mut off = 0;
                for c in &flashed.columns {
                    let got = row_bytes(&mem, c.base + r * c.stride, c.stride);
                    assert_eq!(
                        got,
                        row[off..off + c.stride as usize],
                        "{dev} {}: row {r} after the fill",
                        flashed.name
                    );
                    off += c.stride as usize;
                }
            }
            assert_eq!(
                up.vacate(MODULE, false),
                flashed.capacity,
                "{dev} {}: every row is the module's",
                flashed.name
            );
            for r in 0..flashed.capacity {
                for (c, gap) in flashed.columns.iter().zip(&vacant) {
                    assert_eq!(
                        &row_bytes(&mem, c.base + r * c.stride, c.stride),
                        gap,
                        "{dev} {}: row {r} after the vacate is the vacant row",
                        flashed.name
                    );
                }
            }
            // the vacant rows themselves were never written
            for (c, gap) in flashed.columns.iter().zip(&vacant) {
                if let Some(v) = c.vacant_row {
                    assert_eq!(
                        &row_bytes(
                            &mem,
                            (c.base as i64 + v as i64 * c.stride as i64) as u32,
                            c.stride
                        ),
                        gap
                    );
                }
            }
            checked += 1;
        }
    }
    eprintln!("{checked} tables filled and vacated");
}

/// The glyph tables of the machines and fx services are keyed by the parameter's firmware code (the knob call carries the code, not the page or the cell), so the code of a loaded
/// machine's parameter and the code of a loaded effect's knob are never equal (and each service's method sees only the class it patched): the rows of `machine_param_rows`, `fx_param_rows` and `send_param_rows` of the built image are three disjoint
/// ranges of codes (docs/design/design-system.md, row 4).
#[test]
fn the_parameter_codes_of_machines_and_effects_are_disjoint_ranges_of_the_image() {
    for dev in built_devices() {
        let dev = dev.as_str();
        let Some(tables) = tables_of(dev) else {
            continue;
        };
        // a device without run-time effect pages has no `fx_param_rows`
        if !tables.iter().any(|t| t.name == "fx_param_rows") {
            continue;
        }
        let ranges: Vec<(&str, u32, u32)> =
            ["machine_param_rows", "fx_param_rows", "send_param_rows"]
                .into_iter()
                .map(|name| {
                    let t = tables
                        .iter()
                        .find(|t| t.name == name)
                        .unwrap_or_else(|| panic!("{dev}: the image has no {name}"));
                    assert!(t.capacity > 0, "{dev}: {name} has rows");
                    (name, t.first, t.capacity)
                })
                .collect();
        for (i, a) in ranges.iter().enumerate() {
            for b in &ranges[i + 1..] {
                assert!(
                    a.1 + a.2 <= b.1 || b.1 + b.2 <= a.1,
                    "{dev}: the codes of {} {:?} and {} {:?} overlap",
                    a.0,
                    (a.1, a.2),
                    b.0,
                    (b.1, b.2)
                );
            }
        }
    }
}

/// The gap row of `machine_types` is a row nobody selected: a clone of type 0 and no position in the machine list (`core/rows` types.toml reserves the number before the first
/// run-time type for it). Offsets are those of a registry row (`rows_info` words 12 to 19).
#[test]
fn the_vacant_row_of_machine_types_is_a_gap_row_of_the_registry() {
    const O_CLONE: u32 = 44;
    const O_POS: u32 = 48;
    for dev in built_devices() {
        let dev = dev.as_str();
        let Some(tables) = tables_of(dev) else {
            continue;
        };
        let t = tables.iter().find(|t| t.name == "machine_types").unwrap();
        let rows = &t.columns[0];
        let v = rows.vacant_row.unwrap();
        assert_eq!(v, -1, "{dev}: the row before the first run-time type");
        let at =
            (rows.base as i64 + v as i64 * rows.stride as i64 - rows.span_addr as i64) as usize;
        let word = |off: u32| {
            u32::from_be_bytes(
                rows.span[at + off as usize..at + off as usize + 4]
                    .try_into()
                    .unwrap(),
            )
        };
        assert_eq!(word(O_CLONE), 0, "{dev}: a clone of type 0");
        assert_eq!(word(O_POS), 0xffff_ffff, "{dev}: not in the machine list");
    }
}

/// The boot values of the registry rows of `machine_types` (`core/rows`: `[registry.gap]` and the `position` default of the fields): the stock gap row (the vacant row, one before the
/// first run-time type) has position `0xffffffff`; the reserved rows (`machine_rows`, or the device's own `[rows] reservation`) have position `0xff`, their place in the list left to the
/// registry's `order`; the rows behind them are gap rows again. Every one of them, the vacated rows of the list included, has the gap row's pointer at the empty string as its name word,
/// which the machines list reads a byte through (`MachineList::list`), never zero.
#[test]
fn the_boot_rows_of_machine_types_have_the_gap_position_and_the_reserved_position_and_one_empty_name(
) {
    const O_POS: u32 = 48;
    const O_NAME: u32 = 56;
    for dev in built_devices() {
        let dev = dev.as_str();
        let Some(tables) = tables_of(dev) else {
            continue;
        };
        let file = device_file(dev);
        let reserved = file
            .get("rows")
            .and_then(|r| r.get("reservation"))
            .and_then(|r| r.get("machine_rows"))
            .and_then(|v| v.as_integer())
            .unwrap_or_else(|| file["limits"]["machine_rows"].as_integer().unwrap())
            as i64;
        let t = tables.iter().find(|t| t.name == "machine_types").unwrap();
        let rows = &t.columns[0];
        let row_word = |r: i64, off: u32| {
            let at = (rows.base as i64 + r * rows.stride as i64 - rows.span_addr as i64) as usize
                + off as usize;
            u32::from_be_bytes(rows.span[at..at + 4].try_into().unwrap())
        };
        assert_eq!(row_word(-1, O_POS), 0xffff_ffff, "{dev}: the stock gap row");
        let empty = row_word(-1, O_NAME);
        assert_ne!(empty, 0, "{dev}: the gap row names the empty string");
        for r in 0..i64::from(t.capacity) {
            let pos = if r < reserved { 0xff } else { 0xffff_ffff };
            assert_eq!(
                row_word(r, O_POS),
                pos,
                "{dev}: row {r} of {reserved} reserved"
            );
            assert_eq!(row_word(r, O_NAME), empty, "{dev}: row {r} is unnamed");
        }
    }
}
