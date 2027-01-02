//! `Stage`: one step of the stock signal path.

/// The processor a stage or site runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cpu {
    Sharc,
    Main,
    Peer,
}

impl Cpu {
    /// The processor named so in device data.
    pub fn from_name(name: &str) -> Option<Cpu> {
        match name {
            "sharc" => Some(Cpu::Sharc),
            "main" => Some(Cpu::Main),
            "peer" => Some(Cpu::Peer),
            _ => None,
        }
    }
}

/// A stage: its id, processor and the buses it reads and writes (none for a source or a sink).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage<'a> {
    id: &'a str,
    cpu: Cpu,
    reads: Option<&'a str>,
    writes: Option<&'a str>,
}

impl<'a> Stage<'a> {
    pub(crate) const EMPTY: Stage<'static> = Stage::new("", Cpu::Main, None, None);

    pub const fn new(
        id: &'a str,
        cpu: Cpu,
        reads: Option<&'a str>,
        writes: Option<&'a str>,
    ) -> Stage<'a> {
        Stage {
            id,
            cpu,
            reads,
            writes,
        }
    }

    pub const fn id(&self) -> &'a str {
        self.id
    }

    pub const fn cpu(&self) -> Cpu {
        self.cpu
    }

    pub const fn reads(&self) -> Option<&'a str> {
        self.reads
    }

    pub const fn writes(&self) -> Option<&'a str> {
        self.writes
    }
}
