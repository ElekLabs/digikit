//! The sections of a run-time module (docs/plans/sdk.md 6.1, 6.3): no `.dk.desc` records. The keys table comes from `module.toml`
//! (`[[machine]]`, `[[fx]]`, `[uses.<device>]`) and the DSP entry points are found by name in the DSP object.
//!
//! The names are the toolchain's symbols, with its leading underscore. The prefix `x` is the id with `-` as `_`, or `dsp` of the `[[machine]]` or
//! `[[fx]]` entry of module.toml when DSP code exists under another prefix (the id stays what the keys hash):
//! machine `x`: `_x_render`, `_x_note_on` (global text), optional `_x_desc` (global data, a `dk_machine_desc`: state bytes, stereo, gate);
//! effect `y`: `_y_process` (global text), `_y_desc` (global data, a `dk_fx_desc`);
//! sample pool of machine `x`: `_x_sample_rec` and `_x_sample_ctl` (both or none; one machine of a module has the pool).

use crate::dkmdsp::{self, FxSpec, VoiceSpec};
use crate::dko::Dko;
use crate::error::*;
use crate::module::Module;
use crate::typed::SampleTracksDef;
use std::collections::BTreeMap;

#[derive(Debug)]
pub struct Sections {
    /// The keys table of the header (`dkheader::table`).
    pub keys: Vec<u8>,
    pub dsp: Vec<u8>,
    /// The DSP section has a sample track table.
    pub track_table: bool,
    /// A stereo machine (a desc with `DESC_STEREO`): machine contract 1.2.
    pub stereo: bool,
    /// A machine that reads `gate`: machine contract 1.6.
    pub gate: bool,
}

fn defined(obj: &Dko, name: &str, kind: &str) -> bool {
    obj.symbols.iter().any(|s| {
        s.name == name
            && s.global
            && s.section.as_ref().is_some_and(|sec| {
                obj.sections
                    .iter()
                    .any(|x| &x.name == sec && x.kind == kind)
            })
    })
}

fn require(obj: &Dko, module: &str, what: &str, name: &str, kind: &str) -> Result<()> {
    if defined(obj, name, kind) {
        Ok(())
    } else {
        Err(err!(
            "{module}: {what} needs the DSP symbol {name} (global {kind} of the DSP object), which is not defined"
        ))
    }
}

/// The contract word of a `dk_machine_desc` in the linked DSP object: stereo.
fn desc_flags(obj: &Dko, desc: &str) -> Result<bool> {
    let mut imports = std::collections::BTreeSet::new();
    for r in &obj.relocs {
        if !obj
            .symbols
            .iter()
            .any(|s| s.name == r.symbol && s.section.is_some())
        {
            imports.insert(r.symbol.clone());
        }
    }
    let externs: BTreeMap<String, u64> = imports.into_iter().map(|n| (n, 0)).collect();
    let linked = crate::link::link(obj, crate::dsp::L2_BYTE_BASE as u64, &externs)?;
    let at = linked
        .symbols
        .get(desc)
        .and_then(|a| a.checked_sub(crate::dsp::L2_BYTE_BASE as u64))
        .ok_or_else(|| err!("{desc}: not in the DSP image"))? as usize;
    let b = linked
        .image
        .get(at + 4..at + 8)
        .ok_or_else(|| err!("{desc}: shorter than a machine descriptor"))?;
    let w = u32::from_le_bytes(b.try_into().unwrap());
    Ok(w & dkmdsp::DESC_STEREO != 0)
}

/// What `counts` records of each kind (`((service, kind), records)`) claim in all: the `claims` of each kind's `[[service.record]]` times its number of records, one item for each pool
/// (owner hash, pool name hash), in the order of the pools. A kind no service declares claims nothing.
pub fn record_claims(counts: &[((u32, u32), u32)]) -> Vec<dkheader::Claim> {
    let mut out: Vec<dkheader::Claim> = vec![];
    for &((service, kind), n) in counts {
        for &(k, owner, resource, units) in dkheader::KIND_CLAIMS.iter() {
            if (owner, k) != (service, kind) {
                continue;
            }
            let add = units.saturating_mul(n);
            match out
                .iter_mut()
                .find(|c| (c.owner, c.resource) == (owner, resource))
            {
                Some(c) => c.count = c.count.saturating_add(add),
                None => out.push(dkheader::Claim {
                    owner,
                    resource,
                    count: add,
                }),
            }
        }
    }
    out.sort_by_key(|c| (c.owner, c.resource));
    out.retain(|c| c.count != 0);
    out
}

/// The claims of a module: the `[uses]` counts (`(pool, units)`) and `derived` (from its records), one item for each pool with the larger of the two, none for 0 units.
fn merged_claims(uses: &[((u32, u32), u32)], derived: &[dkheader::Claim]) -> Vec<dkheader::Claim> {
    let mut out: Vec<dkheader::Claim> = vec![];
    let items = uses
        .iter()
        .map(|&((owner, resource), count)| dkheader::Claim {
            owner,
            resource,
            count,
        })
        .chain(derived.iter().copied());
    for c in items {
        match out
            .iter_mut()
            .find(|o| (o.owner, o.resource) == (c.owner, c.resource))
        {
            Some(o) => o.count = o.count.max(c.count),
            None => out.push(c),
        }
    }
    out.retain(|c| c.count != 0);
    out
}

/// A pool of the `fx` service as the header names it: the hashes of the owner and of the pool name (`[[service.resource]]` of services/fx).
fn fx_pool(name: &str) -> (u32, u32) {
    (dkheader::name_hash("fx"), dkheader::name_hash(name))
}

/// The voice a pack carries, which decides whether its machine records claim a SHARC voice row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Voice {
    /// A SHARC voice object (`dsp.l2`): each machine record claims `machines.voice_rows`.
    Sharc,
    /// A peer-CPU voice object (`peer.voice`): the peer has no DSP voice rows, so no `voice_rows` claim (the peer path keeps its own runtime check).
    Peer,
}

/// The header table (`dkheader::table`) of a module for `device`: the `[uses]` counts, the machine and effect keys and the keys of the `[[record]]` entries (generic
/// kinds), grouped by (service, kind). The packer adds the needs of the linked imports.
pub(crate) fn header_table(
    mf: &crate::module::Manifest,
    device: &str,
    voice: Voice,
    mk: Vec<u32>,
    fk: Vec<u32>,
) -> Result<Vec<u8>> {
    let id = &mf.module.id;
    let u = mf.uses.for_device(device);
    let rows = (
        u32::from(u.machine_rows),
        u32::from(u.param_rows),
        u32::from(u.page_rows),
    );
    // the keys by (service, local kind): machines, effects, and the records of generic kinds (`[[record]]`)
    let mut groups: std::collections::BTreeMap<(u32, u32), Vec<u32>> =
        std::collections::BTreeMap::new();
    if !mk.is_empty() {
        groups.insert((dkheader::SERVICE_MACHINE, dkheader::KIND_MACHINE), mk);
    }
    if !fk.is_empty() {
        groups.insert((dkheader::SERVICE_EFFECT, dkheader::KIND_EFFECT), fk);
    }
    for r in &mf.records {
        let kind = dkheader::KIND_NAMES
            .iter()
            .find(|(n, _, _)| *n == r.kind)
            .map(|k| (k.1, k.2))
            .ok_or_else(|| {
                err!(
                    "{id}: [[record]] kind {:?} is not in [[service.record]] of the service manifests",
                    r.kind
                )
            })?;
        if !dkheader::GENERIC_KINDS.contains(&kind) {
            return Err(err!(
                "{id}: [[record]] kind {:?} is not generic: its records come from the declaration tables",
                r.kind
            ));
        }
        let key = crate::register::record_key(id, &r.id);
        let keys = groups.entry(kind).or_default();
        if keys.contains(&key) {
            return Err(err!(
                "{id}: [[record]] kind {:?} id {:?}: its key {key:#x} is already in the module (a hash collision)",
                r.kind,
                r.id
            ));
        }
        keys.push(key);
    }
    // a group of version 4 names the service that owns the kind and the kind local to it
    let key_groups: Vec<dkheader::Group> = groups
        .iter()
        .map(|((service, kind), keys)| dkheader::Group {
            service: *service,
            kind: *kind,
            keys,
        })
        .collect();
    // the claims of the module: what its `[uses]` says (the measured pools, and the rows it counts by hand) and what its records claim (`claims` of the service's
    // `[[service.record]]`, summed over the records); a pool counted both ways takes the larger, so a module that keeps spare rows keeps them
    let record_counts: Vec<((u32, u32), u32)> = groups
        .iter()
        .map(|(kind, keys)| (*kind, keys.len() as u32))
        .collect();
    let mut derived = record_claims(&record_counts);
    if voice == Voice::Peer {
        let voice_rows = (
            dkheader::name_hash("machines"),
            dkheader::name_hash("voice_rows"),
        );
        derived.retain(|c| (c.owner, c.resource) != voice_rows);
    }
    let claims = merged_claims(
        &[
            (dkheader::POOL_MACHINE_ROWS, rows.0),
            (dkheader::POOL_PARAM_ROWS, rows.1),
            (dkheader::POOL_PAGE_ROWS, rows.2),
            (dkheader::POOL_RECORD_BYTES, u32::from(u.record_bytes)),
            (dkheader::POOL_DSP_COST_VOICE, u.dsp_cost_voice),
            (dkheader::POOL_DSP_COST_FX, u.dsp_cost_fx),
            (fx_pool("param_rows"), u32::from(u.fx_param_rows)),
            (fx_pool("send_rows"), u32::from(u.fx_send_rows)),
        ],
        &derived,
    );
    let table = dkheader::Table {
        claims: &claims,
        groups: &key_groups,
        ..Default::default()
    };
    let mut keys = vec![0u8; dkheader::table_size(&table)];
    dkheader::write_table(&table, &mut keys).map_err(|e| err!("{id}: header table: {e:?}"))?;
    Ok(keys)
}

/// The keys table and the DSP section of a new-style module for `device`. `name` is the packed module name (`pack --name`, else the module id): the keys hash it with
/// the `[[machine]]` and `[[fx]]` ids, so an alias made with another name has keys of its own. `dsp_obj` is its DSP object (none: refused, a machine or an effect
/// needs one).
pub fn sections(m: &Module, name: &str, device: &str, dsp_obj: Option<&Dko>) -> Result<Sections> {
    let mf = &m.manifest;
    let id = &mf.module.id;
    let Some(obj) = dsp_obj else {
        if mf.machines.is_empty() && mf.fxs.is_empty() {
            // a tool or a service: no machine or effect keys, no DSP section (a header table with the records and the uses it has)
            return Ok(Sections {
                keys: header_table(mf, device, Voice::Sharc, vec![], vec![])?,
                dsp: vec![],
                track_table: false,
                stereo: false,
                gate: false,
            });
        }
        return Err(err!(
            "{id}: a machine or an effect needs a DSP object for {device}"
        ));
    };
    let mut voices = vec![];
    let mut fxs = vec![];
    let mut stereo = false;
    let mut tracks: Option<SampleTracksDef> = None;
    for x in &mf.machines {
        let (c, src) = x.dsp_prefix();
        let what = format!("machine {:?} (DSP symbol prefix {c:?} from {src})", x.id);
        let render = format!("_{c}_render");
        let note_on = format!("_{c}_note_on");
        require(obj, id, &what, &render, "text")?;
        require(obj, id, &what, &note_on, "text")?;
        let desc = format!("_{c}_desc");
        let desc = defined(obj, &desc, "data").then_some(desc);
        let mut st = false;
        if let Some(d) = &desc {
            st = desc_flags(obj, d)?;
            stereo |= st;
        }
        voices.push(VoiceSpec {
            type_no: crate::register::machine_key(name, &x.id),
            render,
            note_on: Some(note_on),
            desc,
            stereo: st,
            latched: 0,
            ranges: [0; 8],
        });
        let (rec, ctl) = (format!("_{c}_sample_rec"), format!("_{c}_sample_ctl"));
        if defined(obj, &rec, "bss")
            || defined(obj, &rec, "data")
            || defined(obj, &ctl, "bss")
            || defined(obj, &ctl, "data")
        {
            let kind = |n: &str| {
                if defined(obj, n, "bss") {
                    "bss"
                } else {
                    "data"
                }
            };
            require(
                obj,
                id,
                &format!("the sample pool of {what}"),
                &rec,
                kind(&rec),
            )?;
            require(
                obj,
                id,
                &format!("the sample pool of {what}"),
                &ctl,
                kind(&ctl),
            )?;
            if tracks.is_some() {
                return Err(err!("{id}: only one machine of a module has a sample pool"));
            }
            // `local_id` named a table of the module; a module has one table (`dk_sample_pool_open` takes the lowest id), so it is 0
            tracks = Some(SampleTracksDef {
                local_id: 0,
                records: rec,
                control: ctl,
            });
        }
    }
    for y in &mf.fxs {
        let (c, src) = y.dsp_prefix();
        let what = format!("effect {:?} (DSP symbol prefix {c:?} from {src})", y.id);
        let process = format!("_{c}_process");
        let desc = format!("_{c}_desc");
        require(obj, id, &what, &process, "text")?;
        require(obj, id, &what, &desc, "data")?;
        // the routes and the defaults come from the declaration tables at commit; the section needs a valid pair here
        fxs.push(FxSpec {
            process,
            desc,
            defaults: vec![],
            routes: dkmdsp::ROUTE_MASTER | dkmdsp::ROUTE_SEND,
            route: dkmdsp::ROUTE_MASTER,
        });
    }
    let (dsp, gate) = dkmdsp::pack_with_gate(
        obj,
        crate::register::device_id(device)?,
        &voices,
        &fxs,
        tracks.as_ref(),
    )?;
    let mk: Vec<u32> = mf
        .machines
        .iter()
        .map(|x| crate::register::machine_key(name, &x.id))
        .collect();
    let fk: Vec<u32> = mf
        .fxs
        .iter()
        .map(|y| crate::register::effect_id(name, &y.id))
        .collect();
    let keys = header_table(mf, device, Voice::Sharc, mk, fk)?;
    Ok(Sections {
        keys,
        dsp,
        track_table: tracks.is_some(),
        stereo,
        gate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dko::{DkoSection, DkoSymbol};

    const HEAD: &str = "[module]\nid = \"test/m\"\nversion = \"0.1.0\"\nname = \"M\"\ncategory = \"test\"\ntype = \"machine\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\n";

    fn module(extra: &str) -> Module {
        let manifest: crate::module::Manifest = toml::from_str(&format!("{HEAD}{extra}")).unwrap();
        Module {
            manifest,
            objects: vec![],
            payloads: vec![],
            alloc: Default::default(),
            digest: String::new(),
            dir: Default::default(),
            provenance: Default::default(),
            names: Default::default(),
            id_list: None,
        }
    }

    fn sym(name: &str, section: &str, value: u64) -> DkoSymbol {
        DkoSymbol {
            name: name.into(),
            section: Some(section.into()),
            value,
            global: true,
            size: 0,
        }
    }

    /// A DSP object with the given global text symbols (one parcel apart), a data section holding a machine desc with `contract` and
    /// the given global data symbols, and bss.
    fn dsp_object(text: &[&str], data: &[&str], bss: &[&str], contract: u32) -> Dko {
        let words = [dkmdsp::DESC_MAGIC, contract, 1, 1, 8, 8, 0, 0];
        let desc: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
        let mut symbols = vec![];
        for (i, n) in text.iter().enumerate() {
            symbols.push(sym(n, "t", 3 * i as u64));
        }
        for n in data {
            symbols.push(sym(n, "d", 0));
        }
        for (i, n) in bss.iter().enumerate() {
            symbols.push(sym(n, "b", 64 * i as u64));
        }
        Dko {
            format: crate::dko::FORMAT,
            arch: "sharc".into(),
            toolchain: Default::default(),
            sections: vec![
                DkoSection {
                    name: "t".into(),
                    kind: "text".into(),
                    align: 8,
                    size: 48,
                    hex: hex(&[0u8; 48]),
                },
                DkoSection {
                    name: "d".into(),
                    kind: "data".into(),
                    align: 4,
                    size: desc.len() as u32,
                    hex: hex(&desc),
                },
                DkoSection {
                    name: "b".into(),
                    kind: "bss".into(),
                    align: 4,
                    size: 256,
                    hex: String::new(),
                },
            ],
            symbols,
            relocs: vec![],
        }
    }

    const MACHINE: &str = "[[machine]]\nid = \"foo\"\n[uses.dn2]\n\"machines.types\" = 1\n\"machines.param_rows\" = 4\n\"machines.page_rows\" = 1\n\"core.arena\" = 560\n\"machines.voice_cost\" = 6239\n";

    #[test]
    fn a_tool_without_tables_has_a_head_only_header_table_and_no_dsp() {
        let s = sections(&module(""), "test/m", "dn2", None).unwrap();
        assert_eq!(s.keys.len(), dkheader::table::HEAD);
        assert!(s.dsp.is_empty());
    }

    #[test]
    fn a_modules_claims_name_the_pool_and_its_key_groups_name_the_service() {
        let dev = crate::devdata::all()
            .iter()
            .find(|d| d.digikit_id.is_some())
            .unwrap()
            .short
            .clone();
        let m = module(&format!(
            "[uses.{dev}]\n\"machines.types\" = 1\n\"machines.param_rows\" = 4\n\"machines.page_rows\" = 1\n\"core.arena\" = 560\n\"machines.voice_cost\" = 6239\n\"fx.param_rows\" = 5\n\"fx.send_rows\" = 1\n[[record]]\nkind = \"lfo_shape\"\nid = \"a\"\n"
        ));
        let s = sections(&m, "test/m", &dev, None).unwrap();
        let k = dkheader::PackageHeader::parse(&s.keys).unwrap();
        let name = dkheader::name_hash;
        // the rows are claims on pools of the machines service, the record bytes a claim on the core arena
        assert_eq!(k.claim_of(name("machines"), name("types")), 1);
        assert_eq!(k.claim_of(name("machines"), name("param_rows")), 4);
        assert_eq!(k.claim_of(name("machines"), name("page_rows")), 1);
        assert_eq!(k.claim_of(name("core"), name("arena")), 560);
        assert_eq!(k.claim_of(name("machines"), name("voice_cost")), 6239);
        // the rows of an effect module's knobs and send knobs are claims on the fx service's pools
        assert_eq!(k.claim_of(name("fx"), name("param_rows")), 5);
        assert_eq!(k.claim_of(name("fx"), name("send_rows")), 1);
        // the LFO shape key is a key of the lfo service's shape kind, not of the machines service
        let key = crate::register::record_key("test/m", "a");
        assert!(k.provides_key(name("lfo"), dkheader::KIND_LFO_SHAPE, key));
        assert!(!k.provides_key(name("machines"), dkheader::KIND_LFO_SHAPE, key));
    }

    /// The claims of a module are derived from its records: each kind's `claims` in the service's manifest times the number of records of the kind.
    #[test]
    fn the_claims_of_a_module_are_its_records_times_what_a_record_of_each_kind_claims() {
        let name = dkheader::name_hash;
        let c = record_claims(&[
            ((dkheader::SERVICE_MACHINE, dkheader::KIND_MACHINE), 2),
            ((dkheader::SERVICE_PARAM, dkheader::KIND_PARAM), 5),
            ((dkheader::SERVICE_ACTION, dkheader::KIND_ACTION), 9),
            ((dkheader::SERVICE_EFFECT, dkheader::KIND_EFFECT), 1),
            ((dkheader::SERVICE_LFO_SHAPE, dkheader::KIND_LFO_SHAPE), 3),
            ((name("nothing"), 999), 7),
        ]);
        let of = |service: &str, pool: &str| {
            c.iter()
                .find(|x| (x.owner, x.resource) == (name(service), name(pool)))
                .map_or(0, |x| x.count)
        };
        assert_eq!(of("machines", "types"), 2);
        assert_eq!(of("machines", "voice_rows"), 2);
        assert_eq!(of("machines", "param_rows"), 5);
        assert_eq!(of("fx", "slots"), 1);
        assert_eq!(of("lfo", "shapes"), 3);
        // a kind that claims nothing (the action) and a kind no service declares add no item
        assert_eq!(c.len(), 5);
    }

    /// The header table carries the derived claims; a `[uses]` count larger than the derived one is kept (spare rows), a smaller one is raised.
    #[test]
    fn the_header_table_takes_the_larger_of_the_uses_count_and_the_derived_claim() {
        let name = dkheader::name_hash;
        let dev = crate::devdata::all()
            .iter()
            .find(|d| d.digikit_id.is_some())
            .unwrap()
            .short
            .clone();
        let claims = |rows: u32| {
            let table = header_table(
                &module(&format!("[uses.{dev}]\n\"machines.types\" = {rows}\n")).manifest,
                &dev,
                Voice::Sharc,
                vec![1, 2],
                vec![3],
            )
            .unwrap();
            let k = dkheader::PackageHeader::parse(&table).unwrap();
            (
                k.claim_of(name("machines"), name("types")),
                k.claim_of(name("machines"), name("voice_rows")),
                k.claim_of(name("fx"), name("slots")),
            )
        };
        assert_eq!(
            claims(1),
            (2, 2, 1),
            "two machines and one effect, whatever the count says"
        );
        assert_eq!(claims(8), (8, 2, 1), "spare rows the module keeps stay");
    }

    #[test]
    fn a_peer_voice_pack_claims_no_voice_row_and_a_sharc_pack_one_for_each_machine() {
        let name = dkheader::name_hash;
        let dev = crate::devdata::all()
            .iter()
            .find(|d| d.digikit_id.is_some())
            .unwrap()
            .short
            .clone();
        let voice_rows = |voice: Voice| {
            let m = module("");
            let table = header_table(&m.manifest, &dev, voice, vec![1], vec![]).unwrap();
            let k = dkheader::PackageHeader::parse(&table).unwrap();
            (
                k.claim_of(name("machines"), name("types")),
                k.claim_of(name("machines"), name("voice_rows")),
            )
        };
        assert_eq!(voice_rows(Voice::Sharc), (1, 1));
        assert_eq!(
            voice_rows(Voice::Peer),
            (1, 0),
            "the types are claimed, the SHARC voice rows are not"
        );
    }

    #[test]
    fn a_record_entry_puts_its_key_in_the_keys_entry_and_a_typed_or_unknown_kind_is_refused() {
        let m = module("[[record]]\nkind = \"effect\"\nid = \"a\"\n");
        let e = sections(&m, "test/m", "dn2", None).unwrap_err().to_string();
        assert!(e.contains("not generic"), "{e}");
        let m = module("[[record]]\nkind = \"nothing\"\nid = \"a\"\n");
        let e = sections(&m, "test/m", "dn2", None).unwrap_err().to_string();
        assert!(e.contains("not in [[service.record]]"), "{e}");
    }

    #[test]
    fn a_record_key_derives_from_the_module_id_and_the_local_id() {
        let m = module("[[record]]\nkind = \"lfo_shape\"\nid = \"ramp\"\n");
        let key = |name: &str| {
            let s = sections(&m, name, "dn2", None).unwrap();
            let k = dkheader::PackageHeader::parse(&s.keys).unwrap();
            k.keys_of_service(dkheader::SERVICE_LFO_SHAPE, dkheader::KIND_LFO_SHAPE)
                .collect::<Vec<_>>()
        };
        // the module id (`test/m`) feeds the key, as in `module_ids.h`: the packed name does not
        assert_eq!(
            key("test/m"),
            [crate::register::record_key("test/m", "ramp")]
        );
        assert_eq!(key("test/m-copy"), key("test/m"));
    }

    #[test]
    fn the_keys_table_and_the_dsp_entries_come_from_the_manifest_and_the_names() {
        let m = module(&format!("{MACHINE}[[fx]]\nid = \"bar-x\"\n"));
        let obj = dsp_object(
            &["_foo_render", "_foo_note_on", "_bar_x_process"],
            &["_foo_desc", "_bar_x_desc"],
            &[],
            dkmdsp::DESC_CONTRACT | dkmdsp::DESC_STEREO,
        );
        // the effect's desc must be a dk_fx_desc: the machine desc is not
        let e = sections(&m, "test/m", "dn2", Some(&obj))
            .unwrap_err()
            .to_string();
        assert!(e.contains("dk_fx_desc") || e.contains("DKFX"), "{e}");
        let m = module(MACHINE);
        let s = sections(&m, "test/m", "dn2", Some(&obj)).unwrap();
        assert!(s.stereo);
        let k = dkheader::PackageHeader::parse(&s.keys).unwrap();
        assert_eq!((k.machine_rows(), k.param_rows(), k.page_rows()), (1, 4, 1));
        assert_eq!(k.record_bytes(), 560);
        assert_eq!((k.dsp_cost_voice(), k.dsp_cost_fx()), (6239, 0));
        assert!(
            k.machine_keys()
                .eq([crate::register::machine_key("test/m", "foo")])
        );
        assert_eq!(k.n_fx(), 0);
        let d = dkmdsp::DspSection::parse(&s.dsp).unwrap();
        assert_eq!(d.voices.len(), 1);
        assert_eq!(
            d.voices[0].type_no,
            crate::register::machine_key("test/m", "foo")
        );
    }

    #[test]
    fn the_keys_follow_the_packed_name_not_the_module_id() {
        let m = module(MACHINE);
        let obj = dsp_object(&["_foo_render", "_foo_note_on"], &[], &[], 0);
        let s = sections(&m, "test/m-copy", "dn2", Some(&obj)).unwrap();
        let k = dkheader::PackageHeader::parse(&s.keys).unwrap();
        let key = crate::register::machine_key("test/m-copy", "foo");
        assert!(k.machine_keys().eq([key]));
        assert_ne!(key, crate::register::machine_key("test/m", "foo"));
        let d = dkmdsp::DspSection::parse(&s.dsp).unwrap();
        assert_eq!(
            d.voices[0].type_no, key,
            "the voice record names the same key"
        );
    }

    #[test]
    fn the_packed_file_has_the_keys_table_and_needs_no_runtime() {
        let m = module(MACHINE);
        let obj = dsp_object(&["_foo_render", "_foo_note_on"], &[], &[], 0);
        let s = sections(&m, "test/m", "dn2", Some(&obj)).unwrap();
        let o = crate::dkm::Options {
            payloads: vec![],
            identity: None,
            display_name: None,
            interrupt: None,
            name: "test/m".into(),
            version: 0x010203,
            trace: false,
            stereo: s.stereo,
            gate: false,
            service: None,
        };
        let f = crate::dkm::pack_keys(None, &s.keys, &s.dsp, &o).unwrap();
        // the bytes of the old contract pairs are reserved zero; the packer links no import here, so the file needs no runtime version
        assert_eq!(&f[0x38..0x40], &[0u8; 8]);
        assert_eq!(&f[0x30..0x34], &[0u8; 4]);
        let off = u32::from_be_bytes(f[0x90..0x94].try_into().unwrap()) as usize;
        let size = u32::from_be_bytes(f[0x94..0x98].try_into().unwrap()) as usize;
        // the packer adds the needs of the file: a hard need on the machines service (a file, R12-6) for the machine and page records of KEYS; the rest is the table of `sections`
        let packed = dkheader::PackageHeader::parse(&f[off..off + size]).unwrap();
        let built = dkheader::PackageHeader::parse(&s.keys).unwrap();
        let groups = |k: &dkheader::PackageHeader| {
            (0..k.count(dkheader::tag::KEYS))
                .filter_map(|g| k.group_ref(g))
                .map(|g| (g.service, g.kind, g.keys.iter().collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        };
        assert_eq!(groups(&packed), groups(&built));
        assert!(packed.claims().eq(built.claims()));
        let mach = dkheader::name_hash("machines");
        assert!(
            packed.needs().any(|n| n.service == mach && n.hard),
            "a hard need on the machines service"
        );
        let n = crate::dkm::needs(&f).unwrap();
        let claimed = |pool: (u32, u32)| {
            n.claims()
                .iter()
                .find(|c| (c.owner, c.resource) == pool)
                .map_or(0, |c| c.count)
        };
        assert_eq!(
            (
                claimed(dkheader::POOL_MACHINE_ROWS),
                claimed(dkheader::POOL_PARAM_ROWS),
                claimed(dkheader::POOL_PAGE_ROWS)
            ),
            (1, 4, 1)
        );
        assert_eq!(claimed(dkheader::POOL_VOICE_ROWS), 1);
        crate::dkm::Dkm::parse(&f).unwrap();
        // a table that is not a keys table is refused
        assert!(crate::dkm::pack_keys(None, &[1, 2, 3], &s.dsp, &o).is_err());
    }

    #[test]
    fn a_missing_entry_symbol_is_refused_by_name() {
        let m = module(MACHINE);
        let obj = dsp_object(&["_foo_render"], &[], &[], 0);
        let e = sections(&m, "test/m", "dn2", Some(&obj))
            .unwrap_err()
            .to_string();
        assert!(e.contains("_foo_note_on"), "{e}");
        let obj = dsp_object(&["_foo_note_on"], &[], &[], 0);
        let e = sections(&m, "test/m", "dn2", Some(&obj))
            .unwrap_err()
            .to_string();
        assert!(e.contains("_foo_render"), "{e}");
        let e = sections(&m, "test/m", "dn2", None).unwrap_err().to_string();
        assert!(e.contains("DSP object"), "{e}");
        let fx = module("[[fx]]\nid = \"bar\"\n");
        let obj = dsp_object(&["_bar_process"], &[], &[], 0);
        let e = sections(&fx, "test/m", "dn2", Some(&obj))
            .unwrap_err()
            .to_string();
        assert!(e.contains("_bar_desc"), "{e}");
        let obj = dsp_object(&[], &["_bar_desc"], &[], 0);
        let e = sections(&fx, "test/m", "dn2", Some(&obj))
            .unwrap_err()
            .to_string();
        assert!(e.contains("_bar_process"), "{e}");
    }

    #[test]
    fn a_dsp_prefix_replaces_the_id_in_the_symbols_and_not_in_the_keys() {
        let m = module(
            "[[machine]]\nid = \"foo\"\ndsp = \"sn\"\n[[fx]]\nid = \"bar-x\"\ndsp = \"bx\"\n",
        );
        let obj = dsp_object(
            &["_sn_render", "_sn_note_on", "_bx_process"],
            &["_sn_desc"],
            &[],
            dkmdsp::DESC_CONTRACT,
        );
        // the id's own names are not looked for
        let e = sections(&m, "test/m", "dn2", Some(&obj))
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("_bx_desc") && e.contains("\"bx\"") && e.contains("module.toml"),
            "{e}"
        );
        let m = module("[[machine]]\nid = \"foo\"\ndsp = \"sn\"\n");
        let s = sections(&m, "test/m", "dn2", Some(&obj)).unwrap();
        let k = dkheader::PackageHeader::parse(&s.keys).unwrap();
        assert!(
            k.machine_keys()
                .eq([crate::register::machine_key("test/m", "foo")])
        );
        let e = sections(&module(MACHINE), "test/m", "dn2", Some(&obj))
            .unwrap_err()
            .to_string();
        assert!(e.contains("_foo_render") && e.contains("its id"), "{e}");
    }

    #[test]
    fn a_sample_pool_needs_both_symbols() {
        let m = module(MACHINE);
        let obj = dsp_object(
            &["_foo_render", "_foo_note_on"],
            &[],
            &["_foo_sample_rec"],
            0,
        );
        let e = sections(&m, "test/m", "dn2", Some(&obj))
            .unwrap_err()
            .to_string();
        assert!(e.contains("_foo_sample_ctl"), "{e}");
    }
}
