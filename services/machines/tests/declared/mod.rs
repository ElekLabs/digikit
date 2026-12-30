//! What a made-up module declares, as the core gives it to the service (`DeclaredFake`), and the collection filled from it. The system package's reading of the tables is
//! proven in `packages/module-tables`; here the entries are written directly, so a test can hold any value.
#![allow(dead_code)]
use dkrt_abi::declared::{
    unit_kind, DeclaredBind, DeclaredMachine, DeclaredPage, DeclaredParameter,
};
use dkrt_svc_machines::declared::{Collection, CollectionSize};
use dkrt_svc_rows::Carver;
use dkrt_test_support::{load_scratch, DeclaredFake, FakeCore};

/// A text field of an entry: NUL padded.
fn text<const N: usize>(s: &str) -> [u8; N] {
    let mut out = [0; N];
    out[..s.len()].copy_from_slice(s.as_bytes());
    out
}

#[derive(Default)]
pub struct Module(pub DeclaredFake);

impl Module {
    pub fn new() -> Module {
        Module::default()
    }

    /// The next machine of the table: its place.
    pub fn machine(&mut self, label: &str, short: &str) -> u32 {
        self.0.machines.push(DeclaredMachine {
            id: 0,
            label: text(label),
            short_label: text(short),
        });
        self.0.machines.len() as u32 - 1
    }

    /// The next parameter of the table, a knob of `machine` with the range 0 to 127 units, the default `def` and nothing else: its place.
    pub fn knob(&mut self, machine: u32, label: &str, short: &str, def: i32) -> u32 {
        self.0.parameters.push(DeclaredParameter {
            id: dkheader::name_hash(label),
            unit_kind: unit_kind::MACHINE,
            unit: machine,
            max: 127 << 8,
            def: def << 8,
            label: text(label),
            short_label: text(short),
            ..DeclaredParameter::EMPTY
        });
        self.0.parameters.len() as u32 - 1
    }

    pub fn parameter(&mut self, at: u32) -> &mut DeclaredParameter {
        &mut self.0.parameters[at as usize]
    }

    /// The texts of the knob page of `machine` (a page with no `draw`).
    pub fn knob_page(&mut self, machine: u32, label: &str, short: &str) {
        self.0.pages.push(DeclaredPage {
            machine,
            label: text(label),
            short_label: text(short),
            ..DeclaredPage::EMPTY
        });
    }

    /// A canvas page of `machine` with `draw`, `input` and `arg`; `binds` are (encoder, `DK_BIND_*`, index).
    pub fn canvas(
        &mut self,
        machine: u32,
        label: &str,
        flags: u32,
        [draw, input, arg]: [u32; 3],
        binds: &[(usize, u32, u32)],
    ) {
        let mut page = DeclaredPage {
            machine,
            flags,
            draw,
            input,
            arg,
            label: text(label),
            short_label: text("S"),
            ..DeclaredPage::EMPTY
        };
        for &(encoder, kind, index) in binds {
            page.binds[encoder] = DeclaredBind {
                kind: kind as u8,
                index: index as u8,
            };
        }
        self.0.pages.push(page);
    }
}

/// An empty collection with room for every pool of the largest device, over a scratch block that is never freed.
pub fn collection() -> Box<Collection> {
    let size = CollectionSize::pools();
    // SAFETY: the block is leaked and `size.bytes()` long
    Box::new(unsafe {
        size.lay(&mut Carver::over_raw(
            load_scratch(size.bytes()).as_mut_ptr(),
            size.bytes(),
        ))
    })
}

/// `b` filled from the entries the core gives for `module`, as the commit fills it.
pub fn declare(b: &mut Collection, module: &Module) -> Result<(), i32> {
    let core = FakeCore::new();
    let counts = module.0.counts();
    core.declared.borrow_mut().insert(1, module.0.clone());
    b.declare(&core, 1, counts)
}

pub fn declared(module: &Module) -> Box<Collection> {
    let mut b = collection();
    declare(&mut b, module).expect("collected");
    b
}
