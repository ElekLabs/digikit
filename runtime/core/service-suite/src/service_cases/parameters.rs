//! The cases of a service that owns parameters (docs/design/parameter-access.md): they apply to a service whose row has the parameter store part, and run the real
//! `Parameters` of the system package over the service, with a firmware that keeps the values and limits them to the ranges the fixture declared.
use crate::service_declared::Declared;
use crate::service_run::ServiceRun;
use core::cell::{Cell, RefCell};
use core::ffi::c_void;
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::{ParameterInfo, RowCode, Track, TrackLimits, SCOPE_KIT, SCOPE_TRACK};
use dkrt_abi::provider::Status;
use dkrt_abi::service::ServiceTable;
use dkrt_parameters::{Moment, ParameterFirmware, Parameters, Stores};
use dkrt_sdk::{E_CONTEXT, E_HELD, E_NOT_FOUND, E_RANGE, OK};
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
    fn set_value(&self, _: usize, code: RowCode, raw: i32, track: Track, _: [u32; 3]) {
        self.called();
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
            self.parameters
                .get(&self.stores, &self.firmware, &moment, id, Track(track))
        })
    }

    fn set_at(
        &self,
        moment: &Moment<impl Fn() -> bool>,
        id: TargetId,
        track: u32,
        value: i32,
    ) -> Result<(), i32> {
        self.l.core.within(|| {
            self.parameters.set(
                &self.stores,
                &self.firmware,
                moment,
                id,
                Track(track),
                value,
            )
        })
    }

    fn set(&self, id: TargetId, track: u32, value: i32) -> Result<(), i32> {
        self.set_at(&self.moment(true, false), id, track, value)
    }

    /// The first track the gate takes for `p`.
    fn a_track(&self, p: &Declared) -> u32 {
        (0..self.limits().sound_tracks)
            .find(|&t| Some(t) != self.run.absent_track)
            .filter(|_| !p.kit || self.limits().fx_track.is_some())
            .expect("a track for the parameter")
    }

    /// Give the firmware the declared range of each parameter, under the code the service names for it.
    fn declare_ranges(&self) {
        for p in &self.run.parameters {
            let track = match self.limits().fx_track {
                Some(fx) if p.kit => fx,
                _ => self.a_track(p),
            };
            let code = self.l.core.within(|| {
                let (store, row) = self.stores.owner_of(p.id)?;
                store.row_code(row, Track(track))
            });
            let code = code.unwrap_or_else(|e| {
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
        while let Ok(id) = self
            .l
            .core
            .within(|| self.parameters.next(&self.stores, &moment, at))
        {
            assert!(
                all.len() < 1000,
                "{}: the list does not end",
                self.run.f.name
            );
            all.push(id);
            at = id;
        }
        all
    }
}

/// The knob `id` of the module `module`, loaded in `l`'s first record from its packed file, is found by those two names through the real `Parameters`, takes `value` on
/// track 0 and reads it back. The firmware keeps what is written.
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
    let got = l.core.within(|| {
        let p = parameters.find(&stores, &moment, module.as_bytes(), id.as_bytes())?;
        parameters.set(&stores, &firmware, &moment, p, Track(0), value)?;
        parameters.get(&stores, &firmware, &moment, p, Track(0))
    });
    assert_eq!(got, Ok(value), "{module}:{id}");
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
                .within(|| s.parameters.info(&s.stores, &moment, p.id, &mut info))
                .unwrap_or_else(|e| panic!("{}: {:?} has no info: {e}", run.f.name, p.id));
            assert_eq!(
                (info.min, info.max),
                (p.min, p.max),
                "{}: {:?} states another range than declared",
                run.f.name,
                p.id
            );
            assert!(
                info.min <= info.def && info.def <= info.max,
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
            s.set_at(&s.moment(false, false), p.id, track, 1),
            Err(E_CONTEXT)
        );
        assert_eq!(s.set_at(&s.moment(true, true), p.id, track, 1), Err(E_HELD));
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

/// After its module is gone a parameter is found no more: not by its id, and not in the list.
pub fn after_unload_the_parameter_is_gone<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        s.l.unload(0);
        let listed = s.listed();
        for p in &run.parameters {
            assert_eq!(
                s.get(p.id, s.a_track(p)),
                Err(E_NOT_FOUND),
                "{}: {:?} is still there",
                run.f.name,
                p.id
            );
            assert_eq!(
                s.set(p.id, s.a_track(p), 1),
                Err(E_NOT_FOUND),
                "{}",
                run.f.name
            );
            assert!(
                !listed.contains(&p.id),
                "{}: {:?} is still listed",
                run.f.name,
                p.id
            );
        }
    });
}

/// An id is the same after the module is loaded again, so it can be saved.
pub fn after_a_reload_the_same_id_works<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        let before = s.listed();
        s.l.unload(0);
        assert_eq!(
            s.l.load(0, &run.f.a),
            OK,
            "{}: module A is refused",
            run.f.name
        );
        (run.tracks)(&s.l.core);
        assert_eq!(
            s.listed(),
            before,
            "{}: the ids changed over a reload",
            run.f.name
        );
        s.declare_ranges();
        for (n, p) in run.parameters.iter().enumerate() {
            let track = s.a_track(p);
            assert_eq!(s.set(p.id, track, a_value(p, n)), Ok(()), "{}", run.f.name);
            assert_eq!(s.get(p.id, track), Ok(a_value(p, n)), "{}", run.f.name);
        }
    });
}

/// No track that the device bars for a parameter of its declared scope reaches the firmware.
pub fn a_barred_track_is_refused<R: Recipe>(run: &ServiceRun) {
    with_parameters::<R>(run, |s| {
        let limits = s.limits();
        for p in &run.parameters {
            let scope = if p.kit { SCOPE_KIT } else { SCOPE_TRACK };
            let open = |t: u32| match scope {
                SCOPE_KIT => limits
                    .fx_track
                    .is_some_and(|fx| t < limits.sound_tracks || t == fx),
                _ => t < limits.sound_tracks,
            };
            for track in (0..=32).chain([u32::MAX]).filter(|&t| !open(t)) {
                let calls = s.firmware.calls.get();
                assert_eq!(
                    s.get(p.id, track),
                    Err(E_RANGE),
                    "{}: track {track}",
                    run.f.name
                );
                assert_eq!(
                    s.set(p.id, track, 1),
                    Err(E_RANGE),
                    "{}: track {track}",
                    run.f.name
                );
                assert_eq!(
                    s.firmware.calls.get(),
                    calls,
                    "{}: track {track}",
                    run.f.name
                );
            }
        }
    });
}
