#![allow(dead_code)] // each test file uses some of it
//! Shared by the test files of the service: the owner over a routine address that names no code, and a core whose image has the shared table `key_subscribers`.
use dkrt_abi::provider::name_hash;
use dkrt_svc_shortcuts::shortcuts::Shortcuts;
use dkrt_svc_shortcuts::subscription::{KeyRoutine, TABLE};
use dkrt_test_support::{FakeCore, Readers, TableDesc};

/// The address the fake routine stands for.
pub const ROUTINE: u32 = 0x4011_0040;
/// Rows of the fake table (the device value is 16; a test that fills it needs the number).
pub const ROWS: u16 = 3;
/// The firmware number of the first row.
pub const FIRST: u16 = 0;

pub struct FakeRoutine;

impl KeyRoutine for FakeRoutine {
    fn address() -> u32 {
        ROUTINE
    }
}

/// The owner of the tests.
pub type Owner = Shortcuts<FakeRoutine>;

/// The shared table `key_subscribers` as `core/input` describes it: one column of routine pointers, read in the UI task, null when vacant.
pub fn table() -> TableDesc {
    TableDesc::new(name_hash(TABLE), ROWS, FIRST, Readers::UI, 1, 0, &[4]).unwrap()
}

/// A core whose image has the table.
pub fn core_with_table() -> FakeCore {
    let core = FakeCore::new();
    core.set_tables(&[table()], 0);
    core
}

/// The tables a content module declares, as the loader keeps them (the header table) and as its image holds them: what `ModuleTables` reads. Set up on a `FakeCore` by [`Declared`].
pub mod declared {
    use dkheader::{
        name_hash, tag, write_table, ActionItem, KeyBindingItem, PackageHeader, Table,
        ACTION_DEF_ARG, ACTION_DEF_OFF, ACTION_DEF_ON,
    };
    use dkrt_test_support::FakeCore;

    /// Where the module's image is loaded.
    pub const BASE: u32 = 0x4000;

    /// The hash of an action id.
    pub fn id(name: &str) -> u32 {
        name_hash(name)
    }

    /// A trigger action item whose entry is at image offset `at`.
    pub fn trigger(name: &str, at: u32) -> ActionItem {
        ActionItem::new(id(name), at, &name.to_uppercase(), 1, 0, 0).unwrap()
    }

    /// A value action item.
    pub fn value(name: &str, at: u32, min: i32, max: i32) -> ActionItem {
        ActionItem::new(id(name), at, &name.to_uppercase(), 2, min, max).unwrap()
    }

    /// A default key binding of `action`.
    pub fn binding(action: &str, at: u32, hold: u8, press: u16) -> KeyBindingItem {
        KeyBindingItem::new(id(action), at, u16::from(hold), press)
    }

    /// The header table of the module at selection index `sel` holds these items.
    pub fn header(core: &FakeCore, sel: u32, actions: &[ActionItem], bindings: &[KeyBindingItem]) {
        let t = Table {
            actions,
            key_bindings: bindings,
            ..Default::default()
        };
        let mut bytes = vec![0u8; dkheader::table_size(&t)];
        write_table(&t, &mut bytes).unwrap();
        let table = PackageHeader::parse(&bytes).unwrap();
        for tg in [tag::ACTIONS, tag::KEY_BINDINGS] {
            if let Some((n, items)) = table.items(tg) {
                core.set_header_items(sel, tg, n, items);
            }
        }
    }

    /// The module's `dk_action_def` at image offset `at`: `size`, and the words of `on`, `off` and `arg` (a field past `size` is not written).
    pub fn entry(core: &FakeCore, at: u32, size: u32, on: u32, off: u32, arg: u32) {
        let mut mem = core.mem.borrow_mut();
        let def = BASE + at;
        mem.insert(def, size);
        for (field, word) in [
            (ACTION_DEF_ON, on),
            (ACTION_DEF_OFF, off),
            (ACTION_DEF_ARG, arg),
        ] {
            mem.insert(def + field, word);
        }
    }
}
