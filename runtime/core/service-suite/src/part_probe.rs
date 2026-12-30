//! Which parts the row of a `service!` call has, and the owner object that implements them: how the suite builds the row of a service without a recipe written by hand.
//!
//! `RowBuilder::records` and its kin ask the owner object for the trait of the part (`P: Records<FakeCore>`), so a generic function cannot call one only when the row has the part.
//! The macro `service_contract!` calls these probes on the concrete owner type: when the owner implements the part's trait the probe adopts it, and when it does not (a
//! row never has a part its owner lacks, because `service!` needs the trait) the call is the one that says so. Which parts to adopt is read from the row.
use core::marker::PhantomData;
use dkrt_abi::provider::{
    check, Describe, DspPart, ParameterStore, PartLookup, Payloads, Provider, ProviderRow, Query,
    Records, State, Ticker, DESCRIBE_NEWEST, DSP_NEWEST, PARAMETERS_NEWEST, PART_DESCRIBE,
    PART_DSP, PART_PARAMETERS, PART_PAYLOADS, PART_PROCESSOR, PART_QUERY, PART_RECORDS, PART_STATE,
    PART_TICK, PAYLOADS_NEWEST, PROCESSOR_NEWEST, QUERY_NEWEST, RECORDS_NEWEST, STATE_NEWEST,
    TICK_NEWEST,
};
use dkrt_test_support::FakeCore;
use dkrt_test_support::RowBuilder;

/// The owner object `P` as a subject of method lookup: the probes are the methods of the traits below.
pub struct Probe<P>(PhantomData<P>);

impl<P> Probe<P> {
    pub fn new() -> Self {
        Probe(PhantomData)
    }
}

impl<P> Default for Probe<P> {
    fn default() -> Self {
        Self::new()
    }
}

/// The parts of the row, from the row itself.
pub struct RowParts {
    row: &'static ProviderRow,
}

impl RowParts {
    /// The parts of `row`, a static of the service file. Panics for a row the core would refuse.
    pub fn of(row: &'static ProviderRow) -> RowParts {
        // SAFETY: the row is a static of the test binary, so the whole address space is its extent
        unsafe { check(row, 0..usize::MAX) }.expect("a valid row");
        RowParts { row }
    }

    fn has(&self, tag: u32, newest: u16) -> bool {
        // SAFETY: as in `of`
        let row = unsafe { check(self.row, 0..usize::MAX) }.expect("a valid row");
        matches!(row.part(tag, newest), PartLookup::Found { .. })
    }

    pub fn records(&self) -> bool {
        self.has(PART_RECORDS, RECORDS_NEWEST)
    }
    pub fn dsp(&self) -> bool {
        self.has(PART_DSP, DSP_NEWEST)
    }
    pub fn tick(&self) -> bool {
        self.has(PART_TICK, TICK_NEWEST)
    }
    pub fn query(&self) -> bool {
        self.has(PART_QUERY, QUERY_NEWEST)
    }
    pub fn payloads(&self) -> bool {
        self.has(PART_PAYLOADS, PAYLOADS_NEWEST)
    }
    pub fn describe(&self) -> bool {
        self.has(PART_DESCRIBE, DESCRIBE_NEWEST)
    }
    pub fn state(&self) -> bool {
        self.has(PART_STATE, STATE_NEWEST)
    }

    pub fn parameters(&self) -> bool {
        self.has(PART_PARAMETERS, PARAMETERS_NEWEST)
    }

    /// The row has a part the suite has no driver for.
    pub fn unknown(&self) -> bool {
        self.has(PART_PROCESSOR, PROCESSOR_NEWEST)
    }
}

/// One part: the trait `$adopt` (the owner implements `$bound`: the part is adopted) and the trait `$lack`, one step later in method lookup (it is not: the call panics, because
/// the row has the part and the owner cannot be driven through it).
macro_rules! part {
    ($adopt:ident, $lack:ident, $method:ident, $bound:ident, ($($arg:ident: $ty:ty),*), $call:expr) => {
        pub trait $adopt<P> {
            fn $method(&self, b: RowBuilder<P>, $($arg: $ty),*) -> RowBuilder<P>;
        }
        impl<P: Provider<FakeCore> + $bound<FakeCore> + 'static> $adopt<P> for Probe<P> {
            fn $method(&self, b: RowBuilder<P>, $($arg: $ty),*) -> RowBuilder<P> {
                let build: fn(RowBuilder<P>, $($ty),*) -> RowBuilder<P> = $call;
                build(b, $($arg),*)
            }
        }
        pub trait $lack<P> {
            fn $method(&self, b: RowBuilder<P>, $($arg: $ty),*) -> RowBuilder<P>;
        }
        impl<P> $lack<P> for &Probe<P> {
            fn $method(&self, _: RowBuilder<P>, $(_: $ty),*) -> RowBuilder<P> {
                panic!(concat!("the row has the part `", stringify!($method), "`, and its owner object does not implement it"))
            }
        }
    };
}

part!(AdoptRecords, LackRecords, records, Records, (kinds: &'static [(u32, u32)]), |b, kinds| b.records(kinds));
part!(AdoptDsp, LackDsp, dsp, DspPart, (), |b| b.dsp());
part!(AdoptTick, LackTick, tick, Ticker, (), |b| b.tick());
part!(AdoptQuery, LackQuery, query, Query, (), |b| b.query());
part!(AdoptPayloads, LackPayloads, payloads, Payloads, (), |b| b
    .payloads());
part!(AdoptDescribe, LackDescribe, describe, Describe, (), |b| b
    .describe());
part!(
    AdoptParameters,
    LackParameters,
    parameters,
    ParameterStore,
    (),
    |b| b.parameters()
);
part!(AdoptState, LackState, state, State, (), |b| b.state());

/// The row builder of the owner type `$p` with the parts `$row` (a `RowParts`) has, and the record kinds `$kinds`. A macro because the probes are looked up on the concrete type.
#[macro_export]
#[doc(hidden)]
macro_rules! __dk_adopt_parts {
    ($p:ty, $b:expr, $row:expr, $kinds:expr) => {{
        use $crate::part_probe::*;
        let (row, kinds) = (&$row, $kinds);
        let probe = Probe::<$p>::new();
        let mut b = $b;
        assert!(
            !row.unknown(),
            "the row has a part the suite has no driver for"
        );
        if row.records() {
            b = (&probe).records(b, kinds);
        }
        if row.dsp() {
            b = (&probe).dsp(b);
        }
        if row.tick() {
            b = (&probe).tick(b);
        }
        if row.query() {
            b = (&probe).query(b);
        }
        if row.payloads() {
            b = (&probe).payloads(b);
        }
        if row.describe() {
            b = (&probe).describe(b);
        }
        if row.parameters() {
            b = (&probe).parameters(b);
        }
        if row.state() {
            b = (&probe).state(b);
        }
        b
    }};
}
