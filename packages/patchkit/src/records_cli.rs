//! `patchkit records --json FILE|-`: the records of a module's committed record block, decoded.
//!
//! The rule of each record kind's owning service over the block is `patchkit-tools records --problems` (it takes the service crates; `patchkit` does not).
//!
//! The block is in the format of the register table (`register::Register::parse`). `module:check` and conformance read it from the
//! emulated device (the runtime's `MODULE_COMMIT` event gives its address and size) and take the counts for `[uses]`, the parameter
//! rows (slot, min, max, default, names) and the pages from this output, so no second decoder exists.

use crate::error::*;
use crate::register::Register;
use serde_json::{Value, json};

fn f32_of(bits: u32) -> f64 {
    f32::from_bits(bits) as f64
}

/// The decoded records of the block BYTES as JSON: `counts` (the three `[uses]` numbers) and the rows.
pub fn records_json(bytes: &[u8]) -> Result<Value> {
    let r = Register::parse(bytes)?;
    let params: Vec<Value> = r
        .params
        .iter()
        .map(|p| {
            json!({"index": p.index, "template": p.template, "slot": p.slot, "min": p.min, "max": p.max,
                   "default": p.default, "name": p.name, "short": p.short})
        })
        .collect();
    let machines: Vec<Value> = r
        .machines
        .iter()
        .map(|m| {
            json!({"type": m.type_no, "clone_of": m.clone_of, "position": m.position, "own_dsp": m.own_dsp,
                   "level": m.level, "knobs": m.knobs, "name": m.name, "short": m.short})
        })
        .collect();
    let pages: Vec<Value> = r
        .pages
        .iter()
        .map(|p| json!({"type": p.type_no, "knobs": p.knobs, "level": p.level, "name": p.name, "title": p.title}))
        .collect();
    let effects: Vec<Value> = r
        .effects
        .iter()
        .map(|e| {
            let knobs: Vec<Value> = e
                .knobs
                .iter()
                .map(|k| {
                    // the display word of the fx service's record: bit 0 bipolar, bit 1 stepped (`DK_PARAM_STEPPED`)
                    let mut knob = json!({"position": k.position, "display": k.display & 1, "min": f32_of(k.min),
                           "max": f32_of(k.max), "default": f32_of(k.default), "name": k.name, "short": k.short});
                    if k.display & 2 != 0 {
                        knob["stepped"] = json!(true);
                    }
                    knob
                })
                .collect();
            json!({"fx": e.fx, "id": e.id, "mix": e.mix, "tab": e.tab, "title": e.title, "knobs": knobs})
        })
        .collect();
    // what the records claim, by the `claims` of each kind's `[[service.record]]`: the pools as the hashes of the owner and of the pool name
    let (_, heads) = crate::register::heads(bytes)?;
    let mut counts: Vec<((u32, u32), u32)> = vec![];
    for (service, kind, _) in heads {
        match counts.iter_mut().find(|c| c.0 == (service, kind)) {
            Some(c) => c.1 += 1,
            None => counts.push(((service, kind), 1)),
        }
    }
    let claims: Vec<Value> = crate::major3::record_claims(&counts)
        .iter()
        .map(|c| json!({"owner": format!("{:#010x}", c.owner), "pool": format!("{:#010x}", c.resource), "units": c.count}))
        .collect();
    Ok(json!({
        "counts": {"machine_rows": machines.len(), "param_rows": params.len(), "page_rows": pages.len()},
        "claims": claims,
        "device": r.device,
        "machines": machines, "params": params, "pages": pages, "effects": effects,
    }))
}

/// The subcommand: arguments after `records`.
pub fn run(rest: &[String]) -> Result<()> {
    let files: Vec<&String> = rest.iter().filter(|a| !a.starts_with("--")).collect();
    let json = rest.iter().any(|a| a == "--json");
    let (true, [f]) = (json, files.as_slice()) else {
        return Err(Error("usage: patchkit records --json FILE|-".into()));
    };
    println!(
        "{}",
        serde_json::to_string_pretty(&records_json(&read_block(f)?)?)?
    );
    Ok(())
}

/// The bytes of the block file F, or of stdin for `-`.
pub fn read_block(f: &str) -> Result<Vec<u8>> {
    if f == "-" {
        let mut b = vec![];
        std::io::Read::read_to_end(&mut std::io::stdin(), &mut b)
            .map_err(|e| Error(format!("stdin: {e}")))?;
        return Ok(b);
    }
    std::fs::read(f).map_err(|e| Error(format!("{f}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::register::{Machine, Param};

    fn block() -> Vec<u8> {
        let param = |index| Param {
            index,
            template: 0,
            slot: 0,
            min: 0,
            max: 127,
            default: 0,
            name: "P".to_string(),
            short: "P".to_string(),
            role: Some(0),
        };
        Register {
            device: 2,
            params: vec![param(0), param(1), param(2)],
            machines: vec![Machine {
                type_no: 70,
                clone_of: 0,
                position: 0,
                own_dsp: 0,
                level: 0,
                knobs: [0; crate::register::KNOBS],
                name: "M".to_string(),
                short: "M".to_string(),
            }],
            ..Register::default()
        }
        .encode()
    }

    /// `records --json` says what the records claim: the claims of each kind in its service's manifest times the records of the kind.
    #[test]
    fn the_json_lists_the_claims_of_the_records_by_pool() {
        let doc = records_json(&block()).unwrap();
        let name = dkheader::name_hash;
        let units = |pool: &str| {
            doc["claims"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["pool"] == format!("{:#010x}", name(pool)))
                .map_or(0, |c| c["units"].as_u64().unwrap())
        };
        assert_eq!(units("param_rows"), 3);
        assert_eq!(units("types"), 1);
        assert_eq!(units("voice_rows"), 1);
        assert_eq!(units("page_rows"), 0);
        // the three numbers `module:check` writes into `[uses]` are unchanged
        assert_eq!(doc["counts"]["param_rows"], 3);
    }
}
