//! The cases of a service that owns parameters (docs/design/parameter-access.md): they apply to a service whose row has the parameter store part, and run the real
//! `Parameters` of the system package over the service and the declarations of the core, with a firmware that keeps the values and limits them to the ranges the fixture
//! declared. What the cases see of the service is its one method, `ParameterStore::row_code`.
use crate::service_declared::Declared;
use crate::service_run::ServiceRun;
use core::cell::{Cell, RefCell};
use core::ffi::c_void;
use dkrt_abi::binding::TargetId;
use dkrt_abi::declared::{unit_kind, DeclaredParameter};
use dkrt_abi::parameter::{
    ParameterInfo, ParameterPlace, ParameterRange, RowCode, Track, TrackLimits,
};
use dkrt_abi::provider::Status;
use dkrt_abi::service::ServiceTable;
use dkrt_parameters::{
    locate, Declarations, Device, Found, Moment, ParameterFirmware, Parameters, Stores, Write,
};
use dkrt_sdk::{E_CONTEXT, E_HELD, E_NOT_FOUND, OK};
use dkrt_test_support::contract::{locked, Lifecycle};
use dkrt_test_support::{Provided, Recipe};
use std::collections::BTreeMap;

/// The firmware the cases write to: one value for each (code, track), limited to the range of the code.
#[derive(Default)]
struct Firmware {
    ranges: RefCell<BTreeMap<u32, (i32, i32)>>,
    values: RefCell<BTreeMap<(u32, u32), i32>>,
    /// The calls made so far.
    calls: Cell<u32>,
    /// The switches of the last write (`Write`).
    switches: Cell<[u32; 3]>,
}

impl Firmware {
    fn called(&self) {
        self.calls.set(self.calls.get() + 1);
    }
}

impl ParameterFirmware for Firmware {
    fn object_of(&self, _: RowCode, track: Track) -> Result<usize, Status> {
        self.called();
        Ok(1 + track.0 as usize)
    }
    fn value(&self, object: usize, code: RowCode) -> i32 {
        self.called();
        let key = (code.0, object as u32 - 1);
        self.values.borrow().get(&key).copied().unwrap_or(0)
    }
    fn set_value(&self, _: usize, code: RowCode, raw: i32, track: Track, switches: [u32; 3]) {
        self.called();
        self.switches.set(switches);
        let range = self.ranges.borrow().get(&code.0).copied();
        let limited = range.map_or(raw, |(min, max)| raw.clamp(min, max));
        self.values.borrow_mut().insert((code.0, track.0), limited);
    }
}

/// Module `a` loaded, and the store over the service that holds it.
struct Loaded<'a, 'f, R: Recipe> {
    run: &'a ServiceRun,
    l: &'a Lifecycle<'f, Provided<R>>,
    stores: Stores,
    parameters: Parameters,
    firmware: Firmware,
}

impl<'a, 'f, R: Recipe> Loaded<'a, 'f, R> {
    fn over(run: &'a ServiceRun, l: &'a Lifecycle<'f, Provided<R>>) -> Self {
        let rows = Box::leak(Box::new([*l.driver.handle()]));
        let stores = Stores::new(ServiceTable {
            rows,
            core: &l.core as *const _ as *const c_void,
        });
        let loaded = Loaded {
            run,
            l,
            stores,
            parameters: Parameters::new(),
            firmware: Firmware::default(),
        };
        assert!(
            !run.parameters.is_empty(),
            "{}: the row has the parameter store part and the fixture declares no parameter (`ServiceFixture::parameters`)",
            run.f.name
        );
        loaded
    }

    fn limits(&self) -> &'static TrackLimits {
        TrackLimits::of(self.run.f.device).expect("the device has track limits")
    }

    fn moment(&self, ui_task: bool, held: bool) -> Moment<impl Fn() -> bool> {
        Moment::new(ui_task, TrackLimits::of(self.run.f.device), move || held)
    }

    fn get(&self, id: TargetId, track: u32) -> Result<i32, i32> {
        let moment = self.moment(true, false);
        self.l.core.within(|| {
            self.parameters.get(
                &Device::new(&self.l.core, &self.stores, &self.firmware),
                &moment,
                id,
                Track(track),
            )
        })
    }

    fn write_at(
        &self,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        track: u32,
        value: i32,
        write: Write,
    ) -> Result<(), i32> {
        self.l.core.within(|| {
            self.parameters.set(
                &Device::new(&self.l.core, &self.stores, &self.firmware),
                moment,
                id,
                Track(track),
                value,
                write,
            )
        })
    }

    fn set(&self, id: TargetId, track: u32, value: i32) -> Result<(), i32> {
        self.write_at(&self.moment(true, false), id, track, value, Write::Base)
    }

    /// The knobs that the modules in the records `owners` declare, in the order of their records and tables.
    fn declared_by(&self, owners: &[u8]) -> Vec<(u8, TargetId)> {
        let core = &self.l.core;
        let mut entry = DeclaredParameter::EMPTY;
        let mut knobs = Vec::new();
        core.within(|| {
            for &owner in owners {
                let mut index = 0;
                while Declarations::parameter(core, owner, index, &mut entry) {
                    if entry.unit_kind != unit_kind::SETTING {
                        let module = Declarations::module(core, owner);
                        knobs.push((owner, TargetId::new(module, entry.id)));
                    }
                    index += 1;
                }
            }
        });
        knobs
    }

    /// The first track the gate takes for `p`.
    fn a_track(&self, p: &Declared) -> u32 {
        (0..self.limits().sound_tracks)
            .find(|&t| Some(t) != self.run.absent_track)
            .filter(|_| !p.kit || self.limits().fx_track.is_some())
            .expect("a track for the parameter")
    }

    /// Where the declarations say `id` stands.
    fn place(&self, id: TargetId) -> ParameterPlace {
        let mut info = ParameterInfo::EMPTY;
        let found = self
            .l
            .core
            .within(|| locate(&self.l.core, id, &mut info))
            .unwrap_or_else(|e| panic!("{}: {id:?} is not declared: {e}", self.run.f.name));
        match found {
            Found::Place(at) => at,
            Found::Word(_) => panic!("{}: {id:?} is a setting", self.run.f.name),
        }
    }

    /// The service's answer for the row at `at` on `track`.
    fn row_code(&self, at: &ParameterPlace, track: u32) -> Result<RowCode, Status> {
        let mut range = ParameterRange::default();
        self.l
            .core
            .within(|| self.stores.row_code(at, Some(Track(track)), &mut range))
    }

    /// The track the service is asked about for `p`.
    fn row_track(&self, p: &Declared) -> u32 {
        match self.limits().fx_track {
            Some(fx) if p.kit => fx,
            _ => self.a_track(p),
        }
    }

    /// Give the firmware the declared range of each parameter, under the code the service names for it.
    fn declare_ranges(&self) {
        for p in &self.run.parameters {
            let track = self.row_track(p);
            let code = self.row_code(&self.place(p.id), track).unwrap_or_else(|e| {
                panic!(
                    "{}: {:?} has no number on track {track}: {e}",
                    self.run.f.name, p.id
                )
            });
            self.firmware
                .ranges
                .borrow_mut()
                .insert(code.0, (p.min, p.max));
        }
    }

    /// The ids the store lists.
    fn listed(&self) -> Vec<TargetId> {
        let moment = self.moment(true, false);
        let mut all = Vec::new();
        let mut at = TargetId::new(0, 0);
        while let Ok(id) = self.l.core.within(|| {
            self.parameters
                .next(&self.l.core, &self.stores, &moment, at)
        }) {
            assert!(
                !all.contains(&id),
                "{}: {id:?} is listed twice",
                self.run.f.name
            );
            all.push(id);
            at = id;
        }
        all
    }
}

/// The knob `id` of the module `module`, loaded in `l`'s first record from its packed file, is found by those two names through the real `Parameters`, takes `value` on
/// track 0, reads it back, and takes it as a turn too. The firmware keeps what is written.
pub fn a_knob_is_set_by_name<R: Recipe>(
    l: &Lifecycle<'_, Provided<R>>,
    device: u32,
    module: &str,
    id: &str,
    value: i32,
) {
    l.core.load_module(1, module.as_bytes());
    let rows = Box::leak(Box::new([*l.driver.handle()]));
    let stores = Stores::new(ServiceTable {
        rows,
        core: &l.core as *const _ as *const c_void,
    });
    let (parameters, firmware) = (Parameters::new(), Firmware::default());
    let moment = Moment::new(true, TrackLimits::of(device), || false);
    let request = Device::new(&l.core, &stores, &firmware);
    let got = l.core.within(|| {
        let p = parameters.find(&l.core, &moment, module.as_bytes(), id.as_bytes())?;
        let at = |write| parameters.set(&request, &moment, p, Track(0), value, write);
        at(Write::Base)?;
        let base = firmware.switches.get();
        let read = parameters.get(&request, &moment, p, Track(0))?;
        at(Write::Turn)?;
        Ok::<_, i32>((read, base, firmware.switches.get()))
    });
    assert_eq!(got, Ok((value, [0, 0, 1], [1, 1, 1])), "{module}:{id}");
}

/// Run `body` with module `a` loaded, when the service has the part; say that it does not apply when it has none.
fn with_parameters<R: Recipe>(run: &ServiceRun, body: impl FnOnce(&Loaded<'_, '_, R>)) {
    let _g = locked();
    let l = Lifecycle::<Provided<R>>::new(&run.f);
    if !l.driver.handle().has_parameters() {
        run.not_applicable("parameters", "the row has no ParameterStore part");
        return;
    }
    assert_eq!(
        l.load(0, &run.f.a),
        OK,
        "{}: module A is refused",
        run.f.name
    );
    (run.tracks)(&l.core);
    body(&Loaded::over(run, &l));
}

/// A value inside the range of `p`, another for each `n` as far as the range allows.
fn a_value(p: &Declared, n: usize) -> i32 {
    let span = i64::from(p.max) - i64::from(p.min) + 1;
    (i64::from(p.min) + (n as i64 + 1) % span) as i32
}

/// Every knob of the loaded modules `a` and `b` has a name of its own: it is listed once, in the order of the tables, and its name finds it where it stands.
pub fn every_knob_is_listed_once_and_found_by_its_name<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        assert_eq!(
            s.l.load(1, &run.f.b),
            OK,
            "{}: module B is refused",
            run.f.name
        );
        // the made core gives every record one name unless it is told: two modules have two names
        s.l.core.load_module(1, b"fake");
        s.l.core.load_module(2, b"fake_b");
        let declared = s.declared_by(&[1, 2]);
        for (n, (owner, id)) in declared.iter().enumerate() {
            assert!(
                !declared[..n].iter().any(|(_, earlier)| earlier == id),
                "{}: two knobs are named {id:?}",
                run.f.name
            );
            assert_eq!(s.place(*id).owner, *owner, "{}: {id:?}", run.f.name);
        }
        let names: Vec<TargetId> = declared.iter().map(|&(_, id)| id).collect();
        assert_eq!(s.listed(), names, "{}", run.f.name);
    });
}

/// Every declared parameter is listed, and what is set on each is what is read back, whatever was set on the others after it.
pub fn what_is_set_is_read_back<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        let listed = s.listed();
        for p in &run.parameters {
            assert!(
                listed.contains(&p.id),
                "{}: {:?} is not listed",
                run.f.name,
                p.id
            );
        }
        s.declare_ranges();
        for (n, p) in run.parameters.iter().enumerate() {
            assert_eq!(
                s.set(p.id, s.a_track(p), a_value(p, n)),
                Ok(()),
                "{}",
                run.f.name
            );
        }
        for (n, p) in run.parameters.iter().enumerate() {
            assert_eq!(
                s.get(p.id, s.a_track(p)),
                Ok(a_value(p, n)),
                "{}: {:?} does not read what was set",
                run.f.name,
                p.id
            );
        }
    });
}

/// The range the store states is the declared one, its default is inside it, and a set beyond it reads back at its end.
pub fn the_range_limits_a_set<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        s.declare_ranges();
        let moment = s.moment(true, false);
        for p in &run.parameters {
            let mut info = ParameterInfo::EMPTY;
            s.l.core
                .within(|| {
                    s.parameters.info(
                        &Device::new(&s.l.core, &s.stores, &s.firmware),
                        &moment,
                        p.id,
                        &mut info,
                    )
                })
                .unwrap_or_else(|e| panic!("{}: {:?} has no info: {e}", run.f.name, p.id));
            assert_eq!(
                (info.range.min, info.range.max),
                (p.min, p.max),
                "{}: {:?} states another range than declared",
                run.f.name,
                p.id
            );
            assert!(
                info.range.min <= info.range.def && info.range.def <= info.range.max,
                "{}: {:?} has a default outside its range",
                run.f.name,
                p.id
            );
            let track = s.a_track(p);
            for (raw, end) in [(i32::from(i16::MAX), p.max), (i32::from(i16::MIN), p.min)] {
                assert_eq!(s.set(p.id, track, raw), Ok(()), "{}", run.f.name);
                assert_eq!(s.get(p.id, track), Ok(end), "{}: {:?}", run.f.name, p.id);
            }
        }
    });
}

/// A set that is refused calls nothing of the firmware and writes nothing, whatever refused it.
pub fn a_refused_set_writes_nothing<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        let p = &run.parameters[0];
        let track = s.a_track(p);
        let before = s.l.snapshot();
        let unknown = TargetId::new(p.id.module.0, !p.id.item.0);
        assert_eq!(s.set(unknown, track, 1), Err(E_NOT_FOUND), "{}", run.f.name);
        assert_eq!(
            s.write_at(&s.moment(false, false), p.id, track, 1, Write::Base),
            Err(E_CONTEXT)
        );
        match run.absent_track {
            Some(absent) => assert!(
                s.set(p.id, absent, 1).is_err(),
                "{}: track {absent} has no parameter and takes a set",
                run.f.name
            ),
            None => run.not_applicable("a track without the parameter", "every track has it"),
        }
        assert_eq!(
            s.firmware.calls.get(),
            0,
            "{}: the firmware was called",
            run.f.name
        );
        dkrt_test_support::contract::expect(
            "a refused set wrote",
            &run.f,
            &before,
            &s.l.snapshot(),
        );
    });
}

/// While a mode key is held a set lands and a turn is refused.
pub fn a_held_key_refuses_only_a_turn<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        s.declare_ranges();
        let p = &run.parameters[0];
        let (track, held) = (s.a_track(p), s.moment(true, true));
        let value = a_value(p, 0);
        assert_eq!(
            s.write_at(&held, p.id, track, value, Write::Turn),
            Err(E_HELD),
            "{}",
            run.f.name
        );
        assert_eq!(s.write_at(&held, p.id, track, value, Write::Base), Ok(()));
        assert_eq!(s.get(p.id, track), Ok(value), "{}", run.f.name);
    });
}

/// The service keeps no row of a module that left: asked for it, it has none. After the module is loaded again the row is there.
pub fn after_unload_the_row_is_gone<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        let places: Vec<(ParameterPlace, u32)> = run
            .parameters
            .iter()
            .map(|p| (s.place(p.id), s.row_track(p)))
            .collect();
        s.l.unload(0);
        for (at, track) in &places {
            assert_eq!(
                s.row_code(at, *track),
                Err(E_NOT_FOUND),
                "{}: {at:?} is still held",
                run.f.name
            );
        }
        assert_eq!(
            s.l.load(0, &run.f.a),
            OK,
            "{}: module A is refused",
            run.f.name
        );
        (run.tracks)(&s.l.core);
        s.declare_ranges();
        for (n, p) in run.parameters.iter().enumerate() {
            let track = s.a_track(p);
            assert_eq!(s.set(p.id, track, a_value(p, n)), Ok(()), "{}", run.f.name);
            assert_eq!(s.get(p.id, track), Ok(a_value(p, n)), "{}", run.f.name);
        }
    });
}
