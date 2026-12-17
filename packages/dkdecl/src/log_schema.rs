//! The runtime log events as `.proto` files, `sdk/proto/dk/log/*.proto` (docs/plans/typed-log-events.md): the one loader of them.
//!
//! One message per kind, numbered by `option (dk.log_id)`; a ring record keeps its five words and the schema only has to fit them.
//! A field takes a whole word, except fields with `(dk.bits)`: those share words, filled from the low bit up in declaration order.
//! The word of a shared field is named by its fields joined with `_` (the argument names `dklog` and the readers know).
//! Enums are real enums; `GuardKind` is the table of `MACHINE_FAULT`'s guard kinds, every other enum is a set of `u32` constants.
//! The kinds a file retired are `reserved` in a message of `reserved.proto`.
//!
//! `ids.baseline` lists every kind with its number. A kind may not be deleted (retire it into `reserved.proto`), renumbered or renamed, and a new
//! kind is appended to the baseline with a number above the last one. Together with the rule that no id is skipped, numbers are append-only.
//!
//! The loader checks: a kind has an id (1 to 65535, once), no more than five words after packing, only `uint32`, `int32`, `bool` and
//! enum fields (no oneof, repeated, nested type or optional), ascending field numbers, an enum value that fits its bits, enums whose
//! zero is `*_UNSPECIFIED` and whose other values are positive, and every id below the highest one is a kind or reserved.

use prost_reflect::{DescriptorPool, ExtensionDescriptor, Kind, MessageDescriptor, Value};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, String>;

/// Where the log schemas are, relative to `sdk/proto`.
pub const DIR: &str = "dk/log/";
/// The options file they import, relative to `sdk/proto`.
pub const OPTIONS: &str = "dk/options.proto";
/// The committed ids, relative to `sdk/proto`: one `id NAME` per line, ascending, `#` starts a comment.
pub const BASELINE: &str = "dk/log/ids.baseline";
/// The enum that is the table of the guard kinds, not a set of constants.
const GUARD_ENUM: &str = "GuardKind";
/// Words of a ring record.
const WORDS: usize = 5;

/// One kind of log event: its number, name and the names of its five words (`-`: not used).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogKind {
    pub id: u16,
    pub name: String,
    pub args: [String; WORDS],
}

/// The kinds and enums of the log schema files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogSchema {
    kinds: Vec<LogKind>,
    consts: Vec<(String, u32)>,
    guard_kinds: Vec<(u32, String)>,
}

/// A compiler whose files are `texts` (and protox's own `google/protobuf/*`): the imports resolve in memory.
fn compiler(texts: &BTreeMap<String, String>) -> protox::Compiler {
    struct Texts(BTreeMap<String, String>);
    impl protox::file::FileResolver for Texts {
        fn open_file(&self, name: &str) -> std::result::Result<protox::file::File, protox::Error> {
            match self.0.get(name) {
                Some(source) => protox::file::File::from_source(name, source),
                None => Err(protox::Error::file_not_found(name)),
            }
        }
    }
    let mut chain = protox::file::ChainFileResolver::new();
    chain.add(Texts(texts.clone()));
    chain.add(protox::file::GoogleFileResolver::new());
    let mut c = protox::Compiler::with_file_resolver(chain);
    c.include_imports(true);
    c
}

fn extension(pool: &DescriptorPool, name: &str) -> Result<ExtensionDescriptor> {
    pool.get_extension_by_name(name)
        .ok_or_else(|| format!("{OPTIONS}: the option {name} is missing"))
}

/// The kind name of a message name: `ViewChanged` is `VIEW_CHANGED`. The message name is the only spelling, so it must be UpperCamelCase.
fn kind_name(message: &str) -> Result<String> {
    let mut out = String::new();
    for (i, c) in message.chars().enumerate() {
        if !c.is_ascii_alphanumeric() || (i == 0 && !c.is_ascii_uppercase()) {
            return Err(format!(
                "{message}: a log message is named in UpperCamelCase"
            ));
        }
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    let back: String = out
        .split('_')
        .map(|w| {
            let (h, t) = w.split_at(1);
            format!("{h}{}", t.to_ascii_lowercase())
        })
        .collect();
    if back != message {
        return Err(format!(
            "{message}: a log message is named in UpperCamelCase, one capital for each word"
        ));
    }
    Ok(out)
}

fn u32_option(
    opts: &prost_reflect::DynamicMessage,
    ext: &ExtensionDescriptor,
    who: &str,
) -> Result<Option<u32>> {
    if !opts.has_extension(ext) {
        return Ok(None);
    }
    match opts.get_extension(ext).as_ref() {
        Value::U32(n) => Ok(Some(*n)),
        _ => Err(format!("{who}: {} is not a number", ext.full_name())),
    }
}

/// The words of a message: each word is the list of its field names.
fn words_of(m: &MessageDescriptor, bits_ext: &ExtensionDescriptor) -> Result<Vec<Vec<String>>> {
    let mut words: Vec<(u32, Vec<String>)> = vec![];
    // The word that still takes fields with `(dk.bits)`.
    let mut open: Option<usize> = None;
    let mut last = 0;
    for f in m.fields() {
        let who = f.full_name().to_string();
        if f.number() <= last {
            return Err(format!("{who}: field numbers ascend in declaration order"));
        }
        last = f.number();
        if f.is_list() || f.is_map() || f.is_group() || f.containing_oneof().is_some() {
            return Err(format!(
                "{who}: a log field is a plain uint32, int32, bool or enum"
            ));
        }
        let bits = u32_option(&f.options(), bits_ext, &who)?;
        match f.kind() {
            Kind::Uint32 | Kind::Int32 | Kind::Bool => {}
            Kind::Enum(e) => {
                if let Some(b) = bits {
                    let top = e.values().map(|v| v.number()).max().unwrap_or(0);
                    if b < 32 && i64::from(top) >= 1_i64 << b {
                        return Err(format!(
                            "{who}: the value {top} of {} does not fit {b} bits",
                            e.name()
                        ));
                    }
                }
            }
            _ => {
                return Err(format!(
                    "{who}: a log field is a plain uint32, int32, bool or enum"
                ));
            }
        }
        let name = f.name().to_string();
        match bits {
            None => {
                open = None;
                words.push((32, vec![name]));
            }
            Some(b) if !(1..=32).contains(&b) => {
                return Err(format!("{who}: (dk.bits) is 1 to 32"));
            }
            Some(b) => match open {
                Some(i) if words[i].0 + b <= 32 => {
                    words[i].0 += b;
                    words[i].1.push(name);
                }
                _ => {
                    words.push((b, vec![name]));
                    open = Some(words.len() - 1);
                }
            },
        }
    }
    if words.len() > WORDS {
        return Err(format!(
            "{}: {} words after packing, a ring record has {WORDS}",
            m.full_name(),
            words.len()
        ));
    }
    Ok(words.into_iter().map(|(_, names)| names).collect())
}

/// Compares the kinds with the committed baseline: nothing in it is deleted, renumbered or renamed, and what is new is appended above it.
fn check_baseline(
    text: Option<&String>,
    kinds: &[LogKind],
    reserved: &BTreeSet<u32>,
) -> Result<()> {
    let text = text.ok_or_else(|| format!("sdk/proto/{BASELINE} is missing"))?;
    let mut base: Vec<(u32, &str)> = vec![];
    for line in text
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
    {
        let (id, name) = line
            .split_once(' ')
            .ok_or_else(|| format!("{BASELINE}: `{line}` is not `id NAME`"))?;
        let id: u32 = id
            .parse()
            .map_err(|_| format!("{BASELINE}: `{line}`: the id is not a number"))?;
        if base.last().is_some_and(|(last, _)| id <= *last) {
            return Err(format!("{BASELINE}: id {id} does not ascend"));
        }
        base.push((id, name.trim()));
    }
    for (id, name) in &base {
        match kinds.iter().find(|k| u32::from(k.id) == *id) {
            Some(k) if k.name == *name => {}
            Some(k) => {
                return Err(format!(
                    "log id {id} was {name} and is now {}: ids are never reused or renamed",
                    k.name
                ));
            }
            None if reserved.contains(id) => {}
            None => {
                return Err(format!(
                    "log kind {name} (id {id}) is gone: a retired kind keeps its number in reserved.proto"
                ));
            }
        }
    }
    let top = base.last().map_or(0, |(id, _)| *id);
    if let Some(k) = kinds
        .iter()
        .find(|k| !base.iter().any(|(id, _)| *id == u32::from(k.id)))
    {
        if u32::from(k.id) <= top {
            return Err(format!(
                "log kind {} has id {}, below the baseline's last id {top}: ids are append-only",
                k.name, k.id
            ));
        }
        return Err(format!(
            "log kind {} (id {}) is new: append `{} {}` to {BASELINE}",
            k.name, k.id, k.id, k.name
        ));
    }
    Ok(())
}

impl LogSchema {
    /// The schema in `files` (path relative to `sdk/proto`, text), or `None` when there is no file in `DIR`.
    pub fn read(files: &BTreeMap<String, String>) -> Result<Option<LogSchema>> {
        let names: Vec<&String> = files
            .keys()
            .filter(|n| n.starts_with(DIR) && n.ends_with(".proto"))
            .collect();
        if names.is_empty() {
            return Ok(None);
        }
        let mut c = compiler(files);
        for n in &names {
            c.open_file(n).map_err(|e| format!("sdk/proto/{n}: {e}"))?;
        }
        let pool = c.descriptor_pool();
        let id_ext = extension(&pool, "dk.log_id")?;
        let bits_ext = extension(&pool, "dk.bits")?;
        let ours = |n: &str| n.starts_with(DIR);

        let mut kinds: Vec<LogKind> = vec![];
        let mut reserved: BTreeSet<u32> = BTreeSet::new();
        for m in pool.all_messages().filter(|m| ours(m.parent_file().name())) {
            let who = m.full_name().to_string();
            if m.parent_message().is_some() {
                return Err(format!("{who}: a log message is not nested"));
            }
            let Some(id) = u32_option(&m.options(), &id_ext, &who)? else {
                if m.fields().len() == 0 && m.reserved_ranges().next().is_some() {
                    for r in m.reserved_ranges() {
                        reserved.extend(r);
                    }
                    continue;
                }
                return Err(format!("{who}: no (dk.log_id)"));
            };
            let id = u16::try_from(id)
                .ok()
                .filter(|n| *n != 0)
                .ok_or_else(|| format!("{who}: (dk.log_id) is 1 to 65535"))?;
            let mut args: Vec<String> = words_of(&m, &bits_ext)?
                .iter()
                .map(|w| w.join("_"))
                .collect();
            args.resize(WORDS, "-".to_string());
            let mut seen = BTreeSet::new();
            for f in m.fields() {
                if !seen.insert(f.name().to_string()) {
                    return Err(format!("{who}: field {} twice", f.name()));
                }
            }
            kinds.push(LogKind {
                id,
                name: kind_name(m.name())?,
                args: args.try_into().expect("padded to the word count"),
            });
        }
        kinds.sort_by_key(|k| k.id);
        for w in kinds.windows(2) {
            if w[0].id == w[1].id {
                return Err(format!(
                    "log id {} is used by {} and {}",
                    w[0].id, w[0].name, w[1].name
                ));
            }
        }
        let top = kinds
            .last()
            .map_or(0, |k| u32::from(k.id))
            .max(reserved.last().copied().unwrap_or(0));
        let used: BTreeSet<u32> = kinds.iter().map(|k| u32::from(k.id)).collect();
        for id in 1..=top {
            match (used.contains(&id), reserved.contains(&id)) {
                (true, true) => return Err(format!("log id {id} is a kind and is reserved")),
                (false, false) => {
                    return Err(format!(
                        "log id {id} is neither a kind nor reserved: ids are never skipped"
                    ));
                }
                _ => {}
            }
        }

        check_baseline(files.get(BASELINE), &kinds, &reserved)?;

        let mut consts: Vec<(String, u32)> = vec![];
        let mut guard_kinds: Vec<(u32, String)> = vec![];
        for e in pool.all_enums().filter(|e| ours(e.parent_file().name())) {
            let who = e.full_name().to_string();
            if e.parent_message().is_some() {
                return Err(format!("{who}: a log enum is not nested"));
            }
            for (i, v) in e.values().enumerate() {
                let ok = if i == 0 {
                    v.number() == 0 && v.name().ends_with("_UNSPECIFIED")
                } else {
                    v.number() > 0
                };
                if !ok {
                    return Err(format!(
                        "{who}: the first value is 0 and named *_UNSPECIFIED, the others are above 0 ({})",
                        v.name()
                    ));
                }
                if i == 0 {
                    continue;
                }
                let n = v.number().unsigned_abs();
                if e.name() == GUARD_ENUM {
                    if n > 255 {
                        return Err(format!(
                            "{who}: {} is above 255, a guard kind is a byte",
                            v.name()
                        ));
                    }
                    guard_kinds.push((n, v.name().to_ascii_lowercase()));
                } else {
                    consts.push((v.name().to_string(), n));
                }
            }
        }
        consts.sort_by(|a, b| (a.1, &a.0).cmp(&(b.1, &b.0)));
        guard_kinds.sort();
        for (n, _) in &consts {
            if kinds.iter().any(|k| &k.name == n) {
                return Err(format!("{n} is both a log kind and an enum value"));
            }
        }
        Ok(Some(LogSchema {
            kinds,
            consts,
            guard_kinds,
        }))
    }

    /// The kinds, by id.
    pub fn kinds(&self) -> &[LogKind] {
        &self.kinds
    }

    /// The `[[log.kind]]`, `[log.consts]` and `[log.guard_kinds]` tables of the contract document (the part of `[log]` that the schema owns).
    pub fn toml(&self) -> String {
        let mut s = String::new();
        for k in &self.kinds {
            let args: Vec<String> = k.args.iter().map(|a| format!("{a:?}")).collect();
            s.push_str(&format!(
                "\n[[log.kind]]\nid = {}\nname = {:?}\nargs = [{}]\n",
                k.id,
                k.name,
                args.join(", ")
            ));
        }
        if !self.consts.is_empty() {
            s.push_str("\n[log.consts]\n");
            for (n, v) in &self.consts {
                s.push_str(&format!("{n} = {v}\n"));
            }
        }
        if !self.guard_kinds.is_empty() {
            s.push_str("\n[log.guard_kinds]\n");
            for (n, v) in &self.guard_kinds {
                s.push_str(&format!("{n} = {v:?}\n"));
            }
        }
        s
    }
}

#[cfg(test)]
mod tests;
