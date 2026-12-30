//! The fit rule for hosts: does a module (its `dkheader`) fit the pools of a device? The rule is `dkrt-fit` (runtime/core/fit), the code
//! the DIGIKIT menu runs; the web app calls this through `pk_fit` (wasm) and the device tools through `patchkit fit --json -`. Only the wordings
//! for a person (`describe`, `describe_by`) are written here.
//!
//! Request: `{pools: [{owner, name, limit, used, largest, scale?, parentOwner?, parentName?, title?, label?, notOffered?}], needs: [{file_size?, ARENA?, ARENA_XFER?, DSP_AREA?,
//! DSP_ALIGN?, claims?: [{owner, pool, units}]}], empty?: bool}`. A pool is a CAPACITY entry (hashes as numbers) with its shape from the generated catalogue: `scale` is the
//! factor of a pool that counts its largest claim for every unit (the DSP voices; none: a sum) and `parentOwner`, `parentName` the pool it draws from. `title` is what a person
//! calls it. A pool with `notOffered` stands for a resource that its loaded service does not have: no claim on it fits. A claim names a pool by owner and name hashes (the `USES` of a header, as `pk_needs` reports them). With `empty` the pools first become those of a runtime that has
//! loaded nothing (the next boot). A pool the request lacks is not judged. The scale of the voices' pool (`machines.voice_cost`) and the voice terms
//! of its claims come from the device whose DSP headroom is the limit of `core.dsp_cost` ([`device_limits`]); a request does not carry them.
//!
//! Response: `{each, set, line}`.
//! - `each`: per need, null or the short pool when that need alone does not fit.
//! - `set`: null when the needs fit in turn (the sum rule), else `{index, ...short}` of the first that does not.
//! - `line`: the load line (`DSP 52% CPU 1%`) of the pools once every need that fits is taken, in order; a need that does not fit is skipped.
//!
//! A short pool is `{owner, pool, need, free, text, brief, describe, describe_by}`: `text` and `brief` are the device's texts (popup and list
//! row), `describe` is `DSP memory 400 KiB needed, 254 KiB free` and `describe_by` is `DSP memory 146 KiB short`. A short pool that is not offered has `notOffered: true`,
//! and `no service offers <title>` for both descriptions.

use crate::Result;
use dkrt_abi::profiles;
use dkrt_fit::{
    LINE_MAX, Needs, Pool, Shape, Short, claimed, empty, empty_claimed, fits_now, fits_set,
    load_line, short_text, take,
};
use dkrt_sdk::DkrtPool;
use dkrt_sdk::proto::*;
use serde_json::{Map, Value, json};

/// The owner hash of the core pools.
const CORE: u32 = dkheader::name_hash("core");

fn u32_of(v: &Value, what: &str) -> Result<u32> {
    match v {
        Value::Null => Ok(0),
        _ => v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| err!("fit: {what} is not a number of 32 bits")),
    }
}

/// One pool of the request, and what a person calls it.
struct Titled {
    pool: Pool,
    title: String,
    not_offered: bool,
}

fn pools_of(v: &Value) -> Result<Vec<Titled>> {
    let Some(a) = v.as_array() else {
        return Err(err!("fit: pools is not an array"));
    };
    let mut out = vec![];
    for p in a {
        // the runtime's labels are 4 characters padded with spaces (the `LABELS` item); a shorter one from a host is padded the same way, or the text would end at its first zero byte
        let mut label = [b' '; 4];
        if p["label"].as_str().is_none_or(str::is_empty) {
            label = [0u8; 4];
        }
        if let Some(l) = p["label"].as_str() {
            for (i, b) in l.bytes().take(4).enumerate() {
                label[i] = b;
            }
        }
        out.push(Titled {
            pool: Pool {
                row: DkrtPool {
                    owner: u32_of(&p["owner"], "owner")?,
                    name: u32_of(&p["name"], "name")?,
                    limit: u32_of(&p["limit"], "limit")?,
                    used: u32_of(&p["used"], "used")?,
                    largest: u32_of(&p["largest"], "largest")?,
                    limit_kind: 0,
                    label,
                },
                shape: Shape {
                    scale: u32_of(&p["scale"], "scale")?,
                    parent_owner: u32_of(&p["parentOwner"], "parentOwner")?,
                    parent_name: u32_of(&p["parentName"], "parentName")?,
                },
            },
            title: p["title"].as_str().unwrap_or("").to_string(),
            not_offered: p["notOffered"].as_bool() == Some(true),
        });
    }
    Ok(out)
}

/// The profile values of the device of this request, and the scale of the voices' pool (`machines.voice_cost`). CAPACITY does not name the device: it is
/// the profile whose DSP headroom is the limit of `core.dsp_cost`. With no such profile the pool and the claims stay as the request gives them.
fn device_limits(pools: &mut [Titled]) -> &'static [(u32, u32)] {
    let headroom = pools
        .iter()
        .find(|t| t.pool.row.owner == CORE && t.pool.row.name == CORE_POOLS[CORE_POOL_DSP_COST].0)
        .map_or(0, |t| t.pool.row.limit);
    let Some(device) = profiles::ALL
        .iter()
        .find(|p| headroom != 0 && p.dsp_headroom == headroom)
    else {
        return &[];
    };
    for t in pools {
        if (t.pool.row.owner, t.pool.row.name) == dkheader::POOL_DSP_COST_VOICE {
            t.pool.shape.scale = device.dsp_voices;
        }
    }
    profiles::limits(device.id)
}

fn needs_of(v: &Value, limits: &[(u32, u32)]) -> Result<Needs> {
    let g = |k: &str| u32_of(&v[k], k);
    let mut n = Needs::default();
    n.file_size = g("file_size")?;
    n.arena = g("ARENA")?;
    n.arena_xfer = g("ARENA_XFER")?;
    n.dsp_area = g("DSP_AREA")?;
    n.dsp_align = g("DSP_ALIGN")?;
    if let Some(claims) = v["claims"].as_array() {
        for c in claims {
            let (owner, pool) = (u32_of(&c["owner"], "owner")?, u32_of(&c["pool"], "pool")?);
            let units = claimed(limits, owner, pool, u32_of(&c["units"], "units")?);
            n.claim(owner, pool, units)
                .map_err(|_| err!("fit: a need lists more claims than a header can"))?;
        }
    }
    Ok(n)
}

/// `400 KiB` for a size (rounded up for what is needed, down for what is free); bytes below 1 KiB.
fn fmt_size(bytes: u32, up: bool) -> String {
    if bytes < 1024 {
        format!("{bytes} bytes")
    } else if up {
        format!("{} KiB", bytes.div_ceil(1024))
    } else {
        format!("{} KiB", bytes / 1024)
    }
}

/// The core pool `i` of `CORE_POOLS` is the short pool.
fn is(s: &Short, i: usize) -> bool {
    s.is_core(i)
}

/// What a person calls the short pool: the request's title, else the label, else the hash.
fn name_of(s: &Short, pools: &[Titled]) -> String {
    if let Some(t) = pools
        .iter()
        .find(|t| t.pool.row.owner == s.owner && t.pool.row.name == s.name)
        .map(|t| t.title.as_str())
        .filter(|t| !t.is_empty())
    {
        return t.to_string();
    }
    let label: String = String::from_utf8_lossy(&s.label)
        .trim_matches(|c: char| c == '\0' || c == ' ')
        .to_string();
    if label.is_empty() {
        format!("pool {:#010x}", s.name)
    } else {
        label
    }
}

/// One line for a person: `DSP memory 400 KiB needed, 254 KiB free`.
fn describe(s: &Short, name: &str) -> String {
    if is(s, CORE_POOL_STAGE) {
        format!(
            "{name} {} needed, {} at most",
            fmt_size(s.need, true),
            fmt_size(s.free, false)
        )
    } else if is(s, CORE_POOL_DSP_AREA) || is(s, CORE_POOL_ARENA) {
        format!(
            "{name} {} needed, {} free",
            fmt_size(s.need, true),
            fmt_size(s.free, false)
        )
    } else {
        format!("{name} {} needed, {} free", s.need, s.free)
    }
}

/// How much a short pool is over: `CPU memory 3 KiB short`, `parameter rows 2 short`, `file 5 KiB too large`.
fn describe_by(s: &Short, name: &str) -> String {
    let over = s.need.saturating_sub(s.free);
    if is(s, CORE_POOL_STAGE) {
        format!("{name} {} too large", fmt_size(over, true))
    } else if is(s, CORE_POOL_DSP_AREA) || is(s, CORE_POOL_ARENA) {
        format!("{name} {} short", fmt_size(over, true))
    } else {
        format!("{name} {over} short")
    }
}

fn text(buf: &[u8]) -> String {
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf8_lossy(&buf[..n]).into_owned()
}

/// The fields of a short pool (see the module docs).
fn short_json(s: &Short, pools: &[Titled]) -> Map<String, Value> {
    let name = name_of(s, pools);
    let mut buf = [0u8; 48];
    short_text(&mut buf, s, false);
    let long = text(&buf);
    short_text(&mut buf, s, true);
    let mut o = Map::new();
    o.insert("owner".into(), s.owner.into());
    o.insert("pool".into(), s.name.into());
    o.insert("need".into(), s.need.into());
    o.insert("free".into(), s.free.into());
    o.insert("text".into(), long.into());
    o.insert("brief".into(), text(&buf).into());
    let offered = pools
        .iter()
        .find(|t| t.pool.row.owner == s.owner && t.pool.row.name == s.name);
    if let Some(t) = offered.filter(|t| t.not_offered) {
        let what = if t.title.is_empty() {
            "a resource it needs"
        } else {
            &t.title
        };
        let said = format!("no service offers {what}");
        o.insert("notOffered".into(), true.into());
        o.insert("describe".into(), said.clone().into());
        o.insert("describe_by".into(), said.into());
    } else {
        o.insert("describe".into(), describe(s, &name).into());
        o.insert("describe_by".into(), describe_by(s, &name).into());
    }
    o
}

/// Answer one request (see the module docs).
pub fn fit_json(req: &[u8]) -> Result<Value> {
    let req: Value = serde_json::from_slice(req)?;
    let mut titled = pools_of(&req["pools"])?;
    let limits = device_limits(&mut titled);
    let mut pools: Vec<Pool> = titled.iter().map(|t| t.pool).collect();
    let set: Vec<Needs> = match req["needs"].as_array() {
        Some(a) => a
            .iter()
            .map(|n| needs_of(n, limits))
            .collect::<Result<_>>()?,
        None => return Err(err!("fit: needs is not an array")),
    };
    if req["empty"].as_bool().unwrap_or(false) {
        empty(&mut pools);
        for n in &set {
            empty_claimed(&mut pools, n);
        }
    }
    let each: Vec<Value> = set
        .iter()
        .map(|n| {
            fits_now(n, &pools).map_or(Value::Null, |s| Value::Object(short_json(&s, &titled)))
        })
        .collect();
    let mut left = pools.clone();
    let in_turn = match fits_set(&set, &mut left) {
        None => Value::Null,
        Some((index, s)) => {
            let mut o = short_json(&s, &titled);
            o.insert("index".into(), index.into());
            Value::Object(o)
        }
    };
    let mut taken = pools;
    for n in &set {
        if fits_now(n, &taken).is_none() {
            take(n, &mut taken);
        }
    }
    let mut buf = [0u8; LINE_MAX];
    let len = load_line(&taken, &mut buf);
    Ok(json!({ "each": each, "set": in_turn, "line": text(&buf[..len]) }))
}

#[cfg(test)]
mod tests;
