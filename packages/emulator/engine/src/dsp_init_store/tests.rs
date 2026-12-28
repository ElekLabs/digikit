use super::*;
use std::{
    path::{Path, PathBuf},
    sync::{Mutex, atomic::AtomicBool},
};

struct Store {
    root: PathBuf,
    evicted: Mutex<Vec<PathBuf>>,
}

impl PairStore for Store {
    fn root(&self) -> PathBuf {
        self.root.clone()
    }
    fn format(&self) -> u32 {
        1
    }
    fn used(&self, _: &Path) {}
    fn evict_except(&self, keep: &Path) {
        self.evicted.lock().unwrap().push(keep.into());
    }
    fn claim_boot(
        &self,
        _: bool,
        _: &Path,
        _: &dyn Fn() -> bool,
        _: &AtomicBool,
        _: &dyn Fn(u64),
    ) -> crate::BootClaim {
        unreachable!()
    }
}

fn store(root: PathBuf) -> (DspInits, Arc<Store>) {
    let store = Arc::new(Store {
        root,
        evicted: Mutex::default(),
    });
    (DspInits(store.clone()), store)
}

#[test]
fn publish_replaces_the_entry_and_leaves_no_staging_file() {
    let root = std::env::temp_dir().join(format!("digi-dsp-inits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (inits, host) = store(root.clone());
    assert_eq!(inits.read("e"), None);
    inits.publish("e", b"one").unwrap();
    inits.publish("e", b"two").unwrap();
    assert_eq!(inits.read("e").unwrap(), b"two");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    assert_eq!(*host.evicted.lock().unwrap(), vec![root.join("e"); 2]);
    // a root that cannot be a directory: the publish fails and nothing else happens
    let (blocked, host) = store(root.join("e").join("below"));
    assert!(blocked.publish("e", b"x").is_err());
    assert!(host.evicted.lock().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
