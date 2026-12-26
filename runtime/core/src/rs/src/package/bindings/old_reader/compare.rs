use super::module_bindings::ModuleBindings as Old;
use crate::package::bindings::ModuleBindings as New;
use core::ptr::NonNull;
use dkheader::PackageHeader;
use dkrt_abi::binding::ModuleId;
use dkrt_abi::image::{self, Pass};

macro_rules! shown {
    ($view:expr) => {
        match $view {
            Ok(v) => format!(
                "ok {:?} {:?} {:?}",
                v.totals(),
                v.actions().collect::<Vec<_>>(),
                v.defaults()
                    .map(|b| (b.target(), b.source()))
                    .collect::<Vec<_>>()
            ),
            Err(refusal) => format!("{refusal:?}"),
        }
    };
}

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
fn every_packed_module_reads_the_same_with_the_old_and_the_new_loader_reader() {
    let mut all = vec![];
    for dir in std::env::var("DKM_DIRS").expect("DKM_DIRS").split(':') {
        files(std::path::Path::new(dir), &mut all);
    }
    let (mut same, mut skipped, mut tables, mut refused) = (0, 0, 0, 0);
    let mut differ = vec![];
    for path in &all {
        let mut file = std::fs::read(path).unwrap();
        let f = file.as_mut_ptr();
        // SAFETY: `file` holds `file.len()` bytes and outlives every view below.
        unsafe {
            let Ok(head) = image::head(f, file.len() as u32) else {
                skipped += 1;
                continue;
            };
            image::sections(f, &head).expect("sections");
            let word = |at: usize| {
                let w = core::slice::from_raw_parts(f.add(at), 4);
                u32::from_be_bytes([w[0], w[1], w[2], w[3]]) as usize
            };
            let reg = core::slice::from_raw_parts(
                f.add(word(dkheader::H_REG_OFF as usize)),
                word(dkheader::H_REG_SIZE as usize),
            );
            let exports = PackageHeader::parse(reg)
                .ok()
                .and_then(|t| t.items(dkheader::tag::EXPORTS))
                .map_or(&[][..], |(_, items)| items);
            let id = ModuleId(1);
            let old_staged = shown!(Old::parse_staged(id, f, &head, exports));
            let new_staged = shown!(New::parse_staged(id, f, &head, exports));
            let len = head.image_size + head.bss;
            let mut mem = vec![0u32; (len as usize).div_ceil(4)];
            let at = mem.as_mut_ptr().cast::<u8>();
            image::copy(at, f, &head);
            let base = 0x4000_0000;
            image::relocate(at, f, &head, base, &[], Pass::Base);
            let at = NonNull::new(at).unwrap();
            let old = shown!(Old::parse(id, at, base, len, exports));
            let new = shown!(New::parse(id, at, base, len, exports));
            if old_staged.starts_with("ok") && !old_staged.contains("actions: 0") {
                tables += 1;
            }
            if !old.starts_with("ok") {
                refused += 1;
            }
            if old == new && old_staged == new_staged {
                same += 1;
            } else {
                differ.push(format!("{}: {old} / {new}", path.display()));
            }
        }
    }
    println!(
        "compared {same} identical, {} differ, {skipped} skipped (head refused), {tables} with actions, {refused} refused",
        differ.len()
    );
    assert!(differ.is_empty(), "{differ:#?}");
}
