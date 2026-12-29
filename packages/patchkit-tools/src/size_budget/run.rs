//! The command: measure, judge against the baseline, say what grew.

use super::baseline::{Baseline, Finding, PATH};
use super::items::{self, Item, Items};
use super::merge_base::MergeBase;
use super::report::{self, num};
use super::symbols::{Sections, Symbols};
use patchkit::error::*;
use std::collections::BTreeMap;
use std::path::Path;

const USAGE: &str = "usage: patchkit-tools size-budget [--write] [--json]
  --write lowers the limits that lie far above their sizes (it raises and adds nothing); --json prints the sizes";

/// The symbols of an item as they are in the tree.
fn symbols_now(root: &Path, item: &Item, take: Sections) -> Result<Symbols> {
    let mut out = Symbols::default();
    for path in &item.objects {
        let full = root.join(path);
        let text = std::fs::read_to_string(&full).map_err(|e| err!("{path}: {e}"))?;
        let names = patchkit::dko::names_path(&full).and_then(|p| std::fs::read_to_string(p).ok());
        let file = path.rsplit('/').next().unwrap_or(path);
        out.add(&text, names.as_deref(), file, take)
            .map_err(|e| err!("{path}: {e}"))?;
    }
    Ok(out)
}

/// The five largest growths of an item since the merge base, or its largest symbols when the merge base cannot be read.
fn grown(root: &Path, item: &Item, base: &MergeBase) -> Result<(String, Vec<(String, i64)>)> {
    let now = symbols_now(root, item, item.sections)?;
    let before = base.symbols(item).map(|s| (s, &base.commit));
    Ok(match before {
        Ok((before, commit)) => {
            let rows = now.growths(&before, 5);
            let commit = &commit[..commit.len().min(10)];
            if rows.is_empty() {
                (
                    format!(
                        "no symbol grew since {commit} (padding, tables or an earlier commit); the largest"
                    ),
                    now.largest(5),
                )
            } else {
                (format!("largest growths by symbol since {commit}"), rows)
            }
        }
        Err(e) => (
            format!("main's objects cannot be read ({e}); the largest symbols"),
            now.largest(5),
        ),
    })
}

/// Growth inside the room is for a person to see: what grew against main by more than this is printed, and fails nothing.
const NOTED_GROWTH: i64 = 256;

/// The items that grew against main, by the sections of their objects. In CI it also goes to the run's summary page, since the log of a
/// passed task is not shown.
fn print_growth(root: &Path, items: &Items, base: &MergeBase) -> Result<()> {
    let mut lines = vec![];
    for (key, item) in items {
        let now = symbols_now(root, item, item.sections)?.total();
        match base.symbols(item) {
            Ok(before) if now - before.total() > NOTED_GROWTH => lines.push(format!(
                "    {key}: +{} B ({} -> {})",
                num(now - before.total()),
                num(before.total()),
                num(now)
            )),
            Ok(_) => {}
            Err(e) => {
                lines = vec![format!(
                    "    not compared: main's objects cannot be read ({e})"
                )];
                break;
            }
        }
    }
    if lines.is_empty() {
        return Ok(());
    }
    let text = format!(
        "grown against main by more than {NOTED_GROWTH} B, sections of the objects (information):\n{}\n",
        lines.join("\n")
    );
    print!("{text}");
    if let Ok(summary) = std::env::var("GITHUB_STEP_SUMMARY") {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&summary)
            .map_err(|e| err!("{summary}: {e}"))?;
        write!(f, "size budget: {text}").map_err(|e| err!("{summary}: {e}"))?;
    }
    Ok(())
}

/// The ten largest fixed (bss and data) blocks of the system package: information only.
fn print_fixed(root: &Path, items: &Items) -> Result<()> {
    let Some(package) = items.get("package/image") else {
        return Ok(());
    };
    let mut rows = vec![];
    for (kind, take) in [("bss", Sections::Bss), ("data", Sections::Data)] {
        let blocks = symbols_now(root, package, take)?;
        rows.extend(blocks.largest(10).into_iter().map(|(n, v)| (v, kind, n)));
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.cmp(&b.2)));
    println!("ten largest fixed blocks of the system package (information):");
    for (v, kind, name) in rows.into_iter().take(10) {
        println!("    {:>9}  {kind:<4}  {name}", num(v));
    }
    Ok(())
}

pub fn run(root: &Path, args: &[String]) -> Result<()> {
    let (mut write, mut json) = (false, false);
    for a in args {
        match a.as_str() {
            "--write" => write = true,
            "--json" => json = true,
            _ => return Err(err!("size-budget: unknown argument {a}\n{USAGE}")),
        }
    }
    let items = items::measure(root)?;
    let sizes: BTreeMap<String, i64> = items.iter().map(|(k, i)| (k.clone(), i.bytes)).collect();
    if json {
        println!("{}", serde_json::to_string_pretty(&sizes)?);
        return Ok(());
    }
    let file = root.join(PATH);
    let text = std::fs::read_to_string(&file).map_err(|e| err!("{}: {e}", file.display()))?;
    let mut baseline = Baseline::parse(&text).map_err(|e| err!("{e}"))?;
    if write {
        baseline.lower(&sizes);
        std::fs::write(&file, baseline.to_text()).map_err(|e| err!("{}: {e}", file.display()))?;
    }
    println!(
        "  {:<28}{:>10}{:>10}{:>10}",
        "item", "size", "limit", "room"
    );
    for (k, v) in &sizes {
        let (limit, room) = match baseline.limit(k) {
            Some(l) => (num(l), num(l - v)),
            None => ("-".into(), "-".into()),
        };
        println!("  {k:<28}{:>10}{limit:>10}{room:>10}", num(*v));
    }
    print_fixed(root, &items)?;
    // loud: without the merge base a raise cannot be checked
    let base = MergeBase::find(root).map_err(|e| err!("size-budget: {e}"))?;
    let before = base.baseline().map_err(|e| err!("size-budget: {e}"))?;
    print_growth(root, &items, &base)?;
    let findings = baseline.judge(&sizes);
    for f in &findings {
        let symbols = match f {
            Finding::Over { item, .. } => Some(grown(root, &items[item], &base)?),
            _ => None,
        };
        print!("{}", report::finding(f, symbols));
    }
    let unexplained = baseline.unexplained(before.as_ref());
    for u in &unexplained {
        println!("size budget: {u} ({PATH}).");
    }
    let failed = findings.iter().filter(|f| f.fails()).count() + unexplained.len();
    if failed > 0 {
        return Err(err!(
            "size-budget: {failed} item(s) over the limit or unexplained"
        ));
    }
    println!("size budget: {} items within their limits", sizes.len());
    Ok(())
}
