use super::module_shortcuts as old;
use crate::dkm::Dkm;
use crate::module_shortcuts as new;

fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "dkm" || x == "dks") {
            out.push(p);
        }
    }
}

#[test]
fn every_packed_module_reads_the_same_with_the_old_and_the_new_packer_reader() {
    let mut all = vec![];
    for dir in std::env::var("DKM_DIRS").expect("DKM_DIRS").split(':') {
        files(std::path::Path::new(dir), &mut all);
    }
    let (mut same, mut skipped, mut tables, mut refused) = (0, 0, 0, 0);
    let mut differ = vec![];
    for path in &all {
        let file = std::fs::read(path).unwrap();
        let Ok(dkm) = Dkm::parse(&file) else {
            skipped += 1;
            continue;
        };
        let reg = dkheader::PackageHeader::parse(&dkm.register).ok();
        let exports = reg
            .and_then(|t| t.items(dkheader::tag::EXPORTS))
            .map_or(&[][..], |(_, items)| items);
        // the tables by their exports, as `key_binding_stock` finds them
        let symbol = |name: &str| {
            let hash = dkheader::name_hash(name);
            Ok(exports.chunks_exact(8).find_map(|i| {
                let word = |at: usize| u32::from_be_bytes(i[at..at + 4].try_into().unwrap());
                (word(0) == hash).then(|| word(4))
            }))
        };
        let relocs = dkm.reloc_words();
        let o =
            old::ModuleShortcuts::extract(&dkm.image, &relocs, &symbol, old::TableSizes::Packed);
        let n =
            new::ModuleShortcuts::extract(&dkm.image, &relocs, &symbol, new::TableSizes::Packed);
        if o.is_err() {
            refused += 1;
        }
        if n.as_ref().is_ok_and(|s| !s.is_empty()) {
            tables += 1;
        }
        let shown = |s: String| s.replace("old_shortcuts::", "");
        let (o, n) = (shown(format!("{o:?}")), shown(format!("{n:?}")));
        if o == n {
            same += 1;
        } else {
            differ.push(format!("{}: {o} / {n}", path.display()));
        }
    }
    println!(
        "compared {same} identical, {} differ, {skipped} skipped (not parsed), {tables} with tables, {refused} refused",
        differ.len()
    );
    assert!(differ.is_empty(), "{differ:#?}");
}
