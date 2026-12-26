//! The service file's own code over the owner cell, on the host: the builder exports reach the owner through `DK_SVC_OWNER.with` and answer the neutral way when there is none (a
//! null handle, no effect), `dk_machine_param_get` and `dk_machine_param_set` answer "no flow" without an owner, the machine page's hooks pass without one, and the file's `init` step refuses an
//! image without the machines table and leaves the cell empty. The imports of the file (`dkc_*`) are stubs here, and the stub image has no tables.
mod owner;
use core::ptr::{null, null_mut};
use core::sync::atomic::Ordering::SeqCst;
use dkrt_abi::profiles::{DN2, DT2, ST};
use dkrt_sdk::E_NO_REGISTRY;
use dkrt_svc_machines::controls::click_queue::ClickAction;
use dkrt_svc_machines::controls::parameter_access::E_STATE;
use dkrt_svc_machines::native_page::source_pages::SourcePages;
use dkrt_svc_machines::published;
use dkrt_svc_machines::voices::Voices;
use dkrt_svc_rows::RowTable;

// the service file's source, as the ColdFire build has it: the builder calls reach the owner as `crate::DK_SVC_OWNER`
#[path = "../dks/src/lib.rs"]
pub mod file;
use file::builder::{
    dk_machine_add, dk_machine_add_page, dk_machine_page_add_param, dk_machine_page_bind,
    dk_machine_page_bind_local, dk_machine_param_set_bound, dk_machine_param_set_latched,
    dk_machine_param_set_range, dk_machine_param_set_row,
};
use file::fw::{
    click_tick, dk_machine_page_set_turn_scale, dk_machine_param_get, dk_machine_param_set,
    dks_page_key, dks_page_turn, page_key, param_get, param_set, row_turn,
};
pub use file::{builder, clock, fw, glyph, native, playhead, source_pages, DK_SVC_OWNER};
use file::{dk_svc_start, dk_svc_stop};

// the suite defines the `dkc_*` imports: a second copy of the stubs here is a duplicate symbol at the link
use dkrt_service_suite::core_imports as stubs;

use dkrt_test_support::address_map::AddressMap;

/// An action at the address `callback` of a module nobody loaded: these tests take the click and run a closure in its place.
fn action(callback: u32) -> Option<ClickAction> {
    Some(ClickAction {
        module: dkrt_abi::module_callback::ModuleInstance::NONE,
        callback,
        arg: 0,
    })
}

/// The owner started in the cell, ended when the guard goes, also when the test fails.
/// The firmware key id of encoder 0 (`ENC1`) in these tests.
const ENC1_ID: u32 = 41;

/// The owner started in the cell, with the device addresses of the test (the cell is a static, so the map places it at the start).
struct Started {
    // dropped first (fields drop in order): the owner stops inside the map
    _space: dkrt_abi::dev_addr::SpaceGuard<'static>,
    _map: std::rc::Rc<AddressMap>,
}

impl Started {
    fn new() -> Started {
        let map = std::rc::Rc::new(AddressMap::new());
        let space = map.install_shared();
        DK_SVC_OWNER
            .start(|slot| {
                // the cell is a static of the file: its fields have device addresses (the file's `dk_svc_start` does the same)
                let _ = dkrt_abi::dev_addr::DevAddr::of_static(slot.as_ptr());
                let mut m = owner::owner();
                // the table of the parameter rows, as `start_in` opens it (the stub core answers every call with zero)
                m.bind_params_for_test(
                    RowTable::open(&dkrt_svc_rt::ImportCore, "machine_param_rows")
                        .expect("the stub core opens the table"),
                );
                // this start has no device (the owner is made by hand): it takes the click id of encoder 0 a profile gives
                m.clicks().bind_encoders(ENC1_ID);
                slot.write(m);
                // the device the file runs as: a Digitakt II unless a test says another
                stubs::DEVICE.store(DT2.id, SeqCst);
                Ok(())
            })
            .expect("start");
        Started {
            _space: space,
            _map: map,
        }
    }
}

impl Drop for Started {
    fn drop(&mut self) {
        dk_svc_stop();
        stubs::DEVICE.store(0, SeqCst);
    }
}

const NAME: *const u8 = b"A\0".as_ptr();

#[test]
fn without_an_owner_a_builder_call_has_no_handle_and_the_flow_calls_say_no_flow() {
    let _t = dkrt_test_support::contract::locked();
    assert!(DK_SVC_OWNER.with(|_| ()).is_none());
    // SAFETY: the calls read nothing when the cell is empty
    unsafe {
        assert!(dk_machine_add(null_mut(), 0, NAME, NAME).is_null());
        assert!(dk_machine_add_page(null_mut(), NAME, NAME).is_null());
        assert!(dk_machine_page_add_param(null_mut(), NAME, NAME, 1).is_null());
        dk_machine_param_set_range(null_mut(), 0, 1);
        dk_machine_param_set_row(null_mut(), 1);
        dk_machine_param_set_latched(null_mut());
        dk_machine_page_bind(null_mut(), null_mut(), 0);
        dk_machine_page_bind_local(null_mut(), 0, 0);
        assert_eq!(dk_machine_param_get(0, 0), E_STATE);
        assert_eq!(dk_machine_param_set(0, 0, 1), E_STATE);
        assert_eq!(dk_machine_page_set_turn_scale(0, 16), E_STATE);
        dk_machine_param_set_bound(null_mut(), null_mut(), 16);
        // the hooks pass: no click is looked for, and no turn is consumed
        dks_page_key(null(), null());
        assert_eq!(dks_page_turn(null(), null()), 0);
    }
}

#[test]
fn the_file_refuses_an_image_without_the_machines_table_and_keeps_no_owner() {
    let _t = dkrt_test_support::contract::locked();
    let map = AddressMap::new();
    let _space = map.install();
    assert_eq!(dk_svc_start(), Err(E_NO_REGISTRY));
    assert!(DK_SVC_OWNER.with(|_| ()).is_none(), "the cell stays empty");
}

#[test]
fn the_exports_reach_the_started_owner() {
    let _t = dkrt_test_support::contract::locked();
    let started = Started::new();
    // the owner judges the calls: no `begin`, so its gate is closed and the placeholder comes back (not null)
    let ph = DK_SVC_OWNER.with(|m| m.builder().placeholder()).unwrap();
    // SAFETY: the calls compare the pointers and read no memory while the gate is closed
    unsafe {
        assert_eq!(dk_machine_add(null_mut(), 0, NAME, NAME), ph);
        assert_eq!(dk_machine_add_page(ph, NAME, NAME), ph);
        assert_eq!(dk_machine_page_add_param(ph, NAME, NAME, 1), ph);
        // no click flow is open: the owner says so, as the cell did
        assert_eq!(dk_machine_param_get(0, 0), E_STATE);
        // the turn reaches the native handler (the stub image binds none, so nothing is consumed); the hook reads the view first, so it is a zeroed one
        let (view, ev) = ([0u32; 64], [0u32; 8]);
        assert_eq!(
            dks_page_turn(view.as_ptr() as *const u8, ev.as_ptr() as *const u8),
            0
        );
    }
    drop(started);
    assert!(DK_SVC_OWNER.with(|_| ()).is_none());
}

#[test]
fn the_row_reaches_the_object_through_the_owner_guard() {
    let _t = dkrt_test_support::contract::locked();
    // the stub image has no machines table, so `dk_svc_start` refuses: the owner is started directly
    let _o = Started::new();
    dkrt_test_support::contract::row_is_guarded(
        file::dk_svc_row(),
        &|f| {
            DK_SVC_OWNER.with(|_| f());
        },
        &|| DK_SVC_OWNER.refused(),
    );
}

/// The suite builds the row from the parts it finds in it, so a part that the `service!` call drops would go unnoticed there.
#[test]
fn the_file_adopts_the_parts_its_service_call_lists() {
    let row = dkrt_service_suite::RowParts::of(file::dk_svc_row());
    assert!(row.records() && row.tick() && row.describe() && row.state());
    assert!(!row.query() && !row.payloads());
    // the peer-audio call lists `Processor` in place of `Dsp`; `unknown` is the suite's probe for the processor part
    let peer = cfg!(feature = "peer-audio");
    assert_eq!(row.dsp(), !peer);
    assert_eq!(row.unknown(), peer);
}

/// The MODULES reply asks `Describe` on the command handler's task, which may run while the UI task is inside a call of the owner (a tick, a hook, a window): the words are
/// answered at once, from the cells outside the owner, and the owner's guard is never asked.
#[test]
fn describe_answers_while_the_owner_is_busy_in_another_call() {
    use dkrt_abi::provider::ProviderHandle;
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    // SAFETY: the row is a static of the file; the instance is the one `Started` made
    let handle = unsafe {
        ProviderHandle::resolve(
            file::dk_svc_row(),
            0..usize::MAX,
            DK_SVC_OWNER.instance() as *mut core::ffi::c_void,
        )
    }
    .unwrap();
    let core =
        &dkrt_svc_rt::ImportCore as *const dkrt_svc_rt::ImportCore as *const core::ffi::c_void;
    published::reset();
    let mut voices = Voices::new();
    owner::seed(voices.rows_mut(), |v| v.mod_rows[1] = 0b101);
    let types = DK_SVC_OWNER.with(|m| m.reg().types).unwrap();
    voices.publish(&dkrt_svc_rt::ImportCore, &types);
    let ask = || {
        let mut w = [0u32; 8];
        // SAFETY: `core` is the file's `ImportCore`, a zero-sized value
        let n = unsafe { handle.describe(core, 2, &mut w) };
        w[..n].to_vec()
    };
    let idle = ask();
    assert_eq!(
        idle,
        std::vec![0b101, 0, 0, 0, 0],
        "the voice rows of the module, nothing else"
    );
    // the owner is inside a call: a call into it is refused, the words are not
    let busy = DK_SVC_OWNER.with(|_| {
        assert!(
            DK_SVC_OWNER.with(|_| ()).is_none(),
            "the guard refuses a nested call"
        );
        ask()
    });
    assert_eq!(busy, Some(idle));
    published::reset();
}

/// A page whose every firmware read and write enters the owner as a hook of the firmware does (the page's code hook, the hooks a setter fires): the call is answered when the
/// owner is idle and `refused` counts the calls that found it busy.
#[derive(Clone)]
struct ReentrantFw {
    refused: std::rc::Rc<std::cell::Cell<u32>>,
    stored: std::rc::Rc<std::cell::Cell<Option<(usize, u32, i32, u32)>>>,
    /// A step (trig) key is held: the turn is a p-lock, the stock page's.
    step_held: std::rc::Rc<std::cell::Cell<bool>>,
    /// The page's value of the row, raw.
    value: std::rc::Rc<std::cell::Cell<i32>>,
    /// The code the page maps every encoder to (`None`: the encoder number).
    code: std::rc::Rc<std::cell::Cell<Option<i32>>>,
    /// The page's value of the bound's other row.
    partner: std::rc::Rc<std::cell::Cell<i32>>,
    /// The page's track.
    track: std::rc::Rc<std::cell::Cell<u32>>,
    /// The reads and writes of a parameter the firmware was asked for.
    calls: std::rc::Rc<std::cell::Cell<u32>>,
}

impl ReentrantFw {
    fn new() -> ReentrantFw {
        ReentrantFw {
            refused: Default::default(),
            stored: Default::default(),
            step_held: Default::default(),
            value: std::rc::Rc::new(std::cell::Cell::new(0x1200)),
            code: Default::default(),
            partner: Default::default(),
            track: std::rc::Rc::new(std::cell::Cell::new(5)),
            calls: Default::default(),
        }
    }
    /// The owner is entered, as a hook of the firmware does it: `Some` when it was idle.
    fn count(&self) {
        self.calls.set(self.calls.get() + 1);
    }
    fn enter(&self) -> Option<()> {
        let r = DK_SVC_OWNER.with(|_| ());
        if r.is_none() {
            self.refused.set(self.refused.get() + 1);
        }
        r
    }
}

impl dkrt_abi::fw::Fw for ReentrantFw {
    fn mode_key_held(&self) -> bool {
        false
    }
    fn leaves_turn_to_stock(&self) -> bool {
        self.step_held.get()
    }
    fn page_value(&self, _: usize, code: u32) -> i32 {
        // the page's value of a code: the partner's word for the partner row (row 4 of the stub image, code 3), the turned row's for any other
        self.count();
        self.enter().map_or(-7, |()| {
            if code == 3 {
                self.partner.get()
            } else {
                self.value.get()
            }
        })
    }
    fn object(&self, _: usize, _: u32, _: u32) -> usize {
        self.count();
        0x77
    }
    fn object_value(&self, _: usize, _: u32) -> i32 {
        self.count();
        self.partner.get()
    }
    fn store(&self, obj: usize, code: u32, raw: i32, track: u32) {
        self.count();
        if self.enter().is_some() {
            self.stored.set(Some((obj, code, raw, track)));
        }
    }
    fn view_track(&self, _: usize) -> u32 {
        self.enter().map_or(99, |()| self.track.get())
    }
    fn param_code(&self, _: usize, enc: u32) -> i32 {
        self.enter()
            .map_or(-1, |()| self.code.get().unwrap_or(enc as i32))
    }
}

/// The key hook asks the page for the encoder code and the track outside the owner: a page that enters the owner is answered, so the click of a native page's bound knob
/// reaches its action.
#[test]
fn a_click_maps_to_the_module_code_when_the_page_enters_the_owner() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    // the stub image has no registry: the first parameter code is u32::MAX, so code 1 is action slot 2
    DK_SVC_OWNER
        .with(|m| m.clicks().set(2, action(0x4000)))
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let ev = |flags: u32| [0u32, 0, 0, ENC1_ID + 1, flags, 0];
    let (press, release) = (ev(0x01), ev(0x10));
    let fw = ReentrantFw::new();
    // SAFETY: the view and the events are zeroed words of the size the hook reads
    unsafe {
        page_key(|_| fw.clone(), v, press.as_ptr() as *const u8);
        page_key(|_| fw.clone(), v, release.as_ptr() as *const u8);
    }
    let p = DK_SVC_OWNER.with(|m| m.clicks().pending()).unwrap();
    assert_eq!(
        (p.callback, p.track, p.code),
        (0x4000, 5, 1),
        "the click maps to the module's encoder code and the page's track"
    );
    assert_eq!(fw.refused.get(), 0, "the page never found the owner busy");
}

/// The parameter rows the click reads belong to module record `owner` - 1 (0: none): what the table answers for `table_consumer`.
fn own_rows(owner: u32) {
    stubs::CONSUMER.store(owner, std::sync::atomic::Ordering::SeqCst);
}

/// The flow of a click on a row of module record 1, from the page of track 4, opened as the runtime opens it.
fn open_flow() {
    own_rows(2);
    DK_SVC_OWNER
        .with(|m| m.clicks().set(2, action(0x4000)))
        .expect("an owner");
    let page = ReentrantFw::new();
    page.track.set(4);
    click_encoder_0(&page);
    // SAFETY: the click is dropped: only the flow it opens is wanted
    unsafe { click_tick(|_| ()) };
}

/// A press and a release of encoder 0 on a zeroed page view, and the runtime's pass: a click on parameter row 2 is queued when the row has an action.
fn click_encoder_0(fw: &ReentrantFw) {
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let ev = |flags: u32| [0u32, 0, 0, ENC1_ID + 1, flags, 0];
    let (press, release) = (ev(0x01), ev(0x10));
    // SAFETY: the view and the events are zeroed words of the size the hook reads
    unsafe {
        page_key(|_| fw.clone(), v, press.as_ptr() as *const u8);
        page_key(|_| fw.clone(), v, release.as_ptr() as *const u8);
    }
    // the runtime's pass: the owner's tick part (the file's tick is `click_tick`)
    DK_SVC_OWNER.with(|m| {
        dkrt_abi::provider::Ticker::tick(
            m,
            &dkrt_svc_rt::ImportCore,
            dkrt_abi::service::tick_phase::LAST,
        )
    });
}

/// `dk_machine_param_get` reads the page outside the owner: a getter that enters the owner (as a hook does) is answered.
#[test]
fn param_get_reads_the_page_while_the_owner_is_idle() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    open_flow();
    let fw = ReentrantFw::new();
    let v = unsafe { param_get(|_| fw.clone(), 4, 0) };
    assert_eq!(v, 0x1200, "the value the page gave");
    assert_eq!(fw.refused.get(), 0);
}

/// `dk_machine_param_set` stores through the stock setter outside the owner: the hooks the setter fires reach the service.
#[test]
fn param_set_stores_while_the_owner_is_idle() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    open_flow();
    let fw = ReentrantFw::new();
    let r = unsafe { param_set(|_| fw.clone(), 3, 0, 0x2a00) };
    assert_eq!(r, 0);
    assert_eq!(fw.refused.get(), 0);
    assert!(fw.stored.get().is_some(), "the setter ran");
    // the stub core says every row is the module's, so the word past the last row is the one it lacks
    let none = unsafe { param_get(|_| fw.clone(), 3, dkrt_sdk::limits::PARAM_ROWS as u32) };
    assert_eq!(
        none,
        dkrt_svc_machines::controls::parameter_access::E_ARG,
        "a word the module lacks"
    );
}

/// On the Syntakt `dk_machine_param_get` and `dk_machine_param_set` serve the last digital track and refuse the first analog one without a firmware call.
#[test]
fn the_param_calls_refuse_an_analog_track_of_the_syntakt_untouched() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    stubs::DEVICE.store(ST.id, SeqCst);
    open_flow();
    let fw = ReentrantFw::new();
    let get = |track| unsafe { param_get(|_| fw.clone(), track, 0) };
    let set = |track| unsafe { param_set(|_| fw.clone(), track, 0, 0x2a00) };
    assert_eq!(get(7), fw.partner.get(), "the object of track 7 is read");
    assert_eq!(set(7), 0);
    assert_eq!(fw.stored.get().map(|s| s.3), Some(7));
    let calls = fw.calls.get();
    fw.stored.set(None);
    let refused = dkrt_svc_machines::controls::parameter_access::E_ARG;
    assert_eq!((get(8), set(8)), (refused, refused));
    assert_eq!(fw.calls.get(), calls, "no firmware call for track 8");
    assert_eq!(fw.stored.get(), None);
    // the exports themselves refuse it before they reach the firmware
    // SAFETY: a refused call reaches no firmware
    unsafe {
        assert_eq!(dk_machine_param_get(8, 0), refused);
        assert_eq!(dk_machine_param_set(8, 0, 0x2a00), refused);
    }
}

/// A module's click callback (SHOT's open-picker) reads the page with `dk_machine_param_get`: the click runs outside the owner, so the call is answered, not refused with `E_STATE`.
#[test]
fn a_click_callback_that_reads_a_parameter_gets_the_value() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    // the stub image has no registry: code 1 is parameter row 2, action slot 2
    DK_SVC_OWNER
        .with(|m| {
            own_rows(3);
            m.clicks().set(2, action(0x4000));
        })
        .unwrap();
    let fw = ReentrantFw::new();
    click_encoder_0(&fw);
    let mut got = None;
    // SAFETY: the closure stands for the module's callback and reads through the fake page
    unsafe {
        click_tick(|_click| got = Some(param_get(|_| fw.clone(), 5, 0)));
    }
    assert_eq!(
        got,
        Some(0x1200),
        "the callback read the value the page gave"
    );
    assert_eq!(fw.refused.get(), 0);
}

/// A view whose reads enter the owner as the firmware's getters do when a hook runs inside them: `refused` counts the reads that found it busy.
struct ReentrantView {
    refused: std::cell::Cell<u32>,
    ty: i32,
}
impl ReentrantView {
    fn enter(&self) {
        if DK_SVC_OWNER.with(|_| ()).is_none() {
            self.refused.set(self.refused.get() + 1);
        }
    }
}
impl dkrt_svc_machines::native_page::View for ReentrantView {
    fn page_index(&self) -> u32 {
        self.enter();
        0
    }
    fn page_count(&self) -> u32 {
        self.enter();
        2
    }
    fn native_type(&self) -> i32 {
        self.enter();
        self.ty
    }
    fn track(&self) -> u32 {
        self.enter();
        0
    }
    fn value(&self, _: u32) -> i32 {
        self.enter();
        0
    }
    fn invalidate(&self) {}
}

/// The page lookup and the code hook read the view outside the owner: reads that enter it again (a hook inside a firmware getter) are answered, and the page is found.
#[test]
fn the_native_page_lookup_reads_the_view_while_the_owner_is_idle() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    DK_SVC_OWNER.with(|m| m.register_page_for_test(9)).unwrap();
    let view = ReentrantView {
        refused: Default::default(),
        ty: 0,
    };
    assert!(
        native::selected(&view).is_some(),
        "the registered page is found"
    );
    assert_eq!(
        native::code(&view, 3),
        9,
        "encoder 3 maps to the bound code"
    );
    assert_eq!(view.refused.get(), 0, "no read found the owner busy");
    let other = ReentrantView {
        refused: Default::default(),
        ty: 5,
    };
    assert!(native::selected(&other).is_none());
    assert_eq!(
        native::code(&other, 3),
        -1,
        "a type without pages resumes the stock mapper"
    );
    assert_eq!(other.refused.get(), 0);
}

/// A hook enters the owner once: the view is read before, then one `Owner::step` runs `decide` on the table and `act` (one `make` of the view) with the owner idle.
#[test]
fn a_native_hook_enters_the_owner_once() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    DK_SVC_OWNER.with(|m| m.register_page_for_test(9)).unwrap();
    let view = ReentrantView {
        refused: Default::default(),
        ty: 0,
    };
    use dkrt_svc_machines::native_page::{target, View};
    let t = target(|| view.page_index(), || view.native_type());
    let entries = std::cell::Cell::new(0);
    let shown = native::with_page(
        t,
        |_| {
            entries.set(entries.get() + 1);
            // act runs with the owner idle: a read that enters it is answered
            view.enter();
            &view
        },
        |_, page| page.is_some(),
    );
    assert_eq!(shown, Some(true));
    assert_eq!(entries.get(), 1, "one owner entry for the hook");
    assert_eq!(view.refused.get(), 0);
}

/// A click queued for a module that is unloaded before the UI pass runs it is dropped: the file's tick calls nothing (a callback into unloaded code would fault). Both ways a
/// module goes away: its action is cleared (`ClickQueue::set(k, 0)`) and its parameter row loses the owner.
#[test]
fn a_click_queued_for_a_module_unloaded_before_the_tick_is_not_run() {
    let _t = dkrt_test_support::contract::locked();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let ev = |flags: u32| [0u32, 0, 0, ENC1_ID + 1, flags, 0];
    let (press, release) = (ev(0x01), ev(0x10));
    let queue = || {
        let fw = ReentrantFw::new();
        // SAFETY: the view and the events are zeroed words of the size the hook reads
        unsafe {
            page_key(|_| fw.clone(), v, press.as_ptr() as *const u8);
            page_key(|_| fw.clone(), v, release.as_ptr() as *const u8);
        }
    };
    let ran = || {
        let mut n = 0;
        // SAFETY: the closure stands for the module's callback
        unsafe { click_tick(|_| n += 1) };
        n
    };
    for clear_action in [true, false] {
        let _o = Started::new();
        DK_SVC_OWNER
            .with(|m| {
                own_rows(3);
                m.clicks().set(2, action(0x4000));
            })
            .unwrap();
        queue();
        assert_eq!(
            DK_SVC_OWNER.with(|m| m.clicks().pending().callback),
            Some(0x4000)
        );
        DK_SVC_OWNER
            .with(|m| {
                if clear_action {
                    m.clicks().set(2, None);
                } else {
                    own_rows(0);
                }
            })
            .unwrap();
        assert_eq!(
            ran(),
            0,
            "no callback runs (action cleared: {clear_action})"
        );
    }
}

/// The 8 counts that open a knob at rest (the stock dead zone swallows them): the next turn of encoder 2 steps.
fn warm(fw: &ReentrantFw, v: *const u8) {
    let t = [0u32, 0, 0, 3, 8, 0];
    assert!(unsafe { row_turn(|_| fw.clone(), v, t.as_ptr() as *const u8) });
    assert_eq!(fw.stored.get(), None, "the dead zone stores nothing");
}

/// A turn of the encoder under a module's parameter row steps the value by the row's range and stores it through the stock setter; a page with no module row loaded leaves the turn to the stock page.
#[test]
fn a_turn_of_a_module_row_is_stepped_by_the_service() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    // the stub image has no registry: the first parameter code is u32::MAX, so the code of encoder 2 (the fake answers the encoder as the code) is row 3
    own_rows(1);
    DK_SVC_OWNER
        .with(|m| m.steps().set(3, 0, 15 << 8, 1, 0))
        .unwrap()
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let ev = |enc: u32, delta: i32| [0u32, 0, 0, enc + 1, delta as u32, 0];
    let fw = ReentrantFw::new();
    warm(&fw, v);
    let turn = ev(2, 3); // class B: three counts a step
                         // SAFETY: the view and the event are zeroed words of the size the hook reads
    let consumed = unsafe { row_turn(|_| fw.clone(), v, turn.as_ptr() as *const u8) };
    assert!(consumed, "one detent on a module row is the service's");
    assert_eq!(
        fw.stored.get(),
        Some((0x77, 2, 0x0f00, 5)),
        "the page's value (18) plus one unit is above the range 0 to 15: the range clamps it; stored for the page's track"
    );
    assert_eq!(fw.refused.get(), 0, "the page never found the owner busy");
    // with no module row loaded the stock page edits
    own_rows(0);
    fw.stored.set(None);
    let other = ev(2, 1);
    assert!(!unsafe { row_turn(|_| fw.clone(), v, other.as_ptr() as *const u8) });
    assert_eq!(fw.stored.get(), None);
}

/// On the first track that can hold none of our machines a turn stores nothing, a held step key too (the stock page would record a p-lock). The source page of such a
/// track gives no code (`SourcePages::SKIP`); a turn that does name a module's row there is consumed. On the track before it the row is stepped and stored.
#[test]
fn a_turn_past_the_devices_tracks_stores_nothing() {
    let _t = dkrt_test_support::contract::locked();
    for (device, tracks) in [(DT2.id, 16), (DN2.id, 16), (ST.id, 8)] {
        let _o = Started::new();
        stubs::DEVICE.store(device, SeqCst);
        own_rows(1);
        DK_SVC_OWNER
            .with(|m| m.steps().set(3, 0, 15 << 8, 1, 0))
            .unwrap()
            .unwrap();
        let view = [0u32; 64];
        let v = view.as_ptr() as *const u8;
        let turn = [0u32, 0, 0, 3, 3, 0];
        let turned =
            |fw: &ReentrantFw| unsafe { row_turn(|_| fw.clone(), v, turn.as_ptr() as *const u8) };
        let fw = ReentrantFw::new();
        fw.track.set(tracks);
        for held in [false, true] {
            fw.step_held.set(held);
            // what the source page of a barred track answers; the stock turn returns at once on that code
            fw.code.set(Some(SourcePages::SKIP));
            turned(&fw);
            assert_eq!(fw.stored.get(), None, "device {device}: nothing stored");
            fw.code.set(None);
            assert!(turned(&fw), "device {device}: a module's row is consumed");
            assert_eq!(fw.stored.get(), None, "device {device}: nothing stored");
        }
        fw.step_held.set(false);
        fw.track.set(tracks - 1);
        warm(&fw, v);
        assert!(turned(&fw), "device {device}");
        assert_eq!(fw.stored.get(), Some((0x77, 2, 0x0f00, tracks - 1)));
        assert_eq!(fw.refused.get(), 0);
    }
}

/// The bound a module declared holds the turn against the partner's stored word, read from the page at the moment of the turn, and a word already past it is not stored again.
#[test]
fn a_turn_of_a_bound_row_is_held_against_the_partners_stored_word() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    own_rows(1);
    DK_SVC_OWNER
        .with(|m| {
            m.steps().set(3, 0, 127 << 8, 1, 0).unwrap();
            m.steps().set(4, 0, 127 << 8, 1, 0).unwrap();
            m.steps().set_bound(3, 4, 16);
        })
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let fw = ReentrantFw::new();
    warm(&fw, v);
    // START (page value 0x1200) turned up by a unit with END at 0x1250: it stops 16 below END
    fw.partner.set(0x1250);
    let turn = [0u32, 0, 0, 3, 3, 0];
    assert!(unsafe { row_turn(|_| fw.clone(), v, turn.as_ptr() as *const u8) });
    assert_eq!(fw.stored.get().map(|s| s.2), Some(0x1240));
    assert_eq!(fw.refused.get(), 0);
    // END moved below START by an LFO: START is past the bound and a turn up stores nothing; a turn down moves it
    fw.stored.set(None);
    fw.partner.set(0x1000);
    assert!(unsafe { row_turn(|_| fw.clone(), v, turn.as_ptr() as *const u8) });
    assert_eq!(fw.stored.get(), None, "the word is not rewritten");
    let down = [0u32, 0, 0, 3, (-3i32) as u32, 0];
    assert!(unsafe { row_turn(|_| fw.clone(), v, down.as_ptr() as *const u8) });
    // one step of the role's feel (256 words) down from 0x1200: still above the limit (0xff0), but the word was past it, so a turn towards the valid side is stored
    assert_eq!(fw.stored.get().map(|s| s.2), Some(0x1100));
}

/// The coarse byte of the event reaches the row's motion (the role's coarse part).
#[test]
fn a_coarse_turn_of_a_module_row_reaches_the_motion() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    own_rows(1);
    DK_SVC_OWNER
        .with(|m| m.steps().set(3, 0, 127 << 8, 1, 0))
        .unwrap()
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let fw = ReentrantFw::new();
    warm(&fw, v);
    // encoder 2, 5 counts, the coarse byte (word 5) set: the page's value (18) plus the coarse steps of five counts (24 units)
    let turn = [0u32, 0, 0, 3, 5, 1];
    let consumed = unsafe { row_turn(|_| fw.clone(), v, turn.as_ptr() as *const u8) };
    assert!(consumed);
    assert_eq!(fw.stored.get().map(|s| s.2), Some(0x1200 + (24 << 8)));
}

/// A tune-role parameter is a row of the stock TUNE slot: the turn steps the stock word by the stock row's range (the one the lowering gives it) in the fine steps of the tune role (a word a count), however the voice reads its own word (pinned
/// to the default), so the knob turns as the stock TUNE knob does.
#[test]
fn a_turn_on_a_tune_role_row_steps_the_stock_word_in_the_stock_range() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    own_rows(1);
    DK_SVC_OWNER
        .with(|m| m.steps().set(3, 4 * 256, 124 * 256, 1, 4))
        .unwrap()
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let fw = ReentrantFw::new();
    fw.value.set(64 * 256);
    warm(&fw, v);
    for (counts, want) in [(4, 64 * 256 + 4), (-4, 64 * 256 - 4), (40, 64 * 256 + 40)] {
        let t = [0u32, 0, 0, 3, counts as u32, 0];
        assert!(unsafe { row_turn(|_| fw.clone(), v, t.as_ptr() as *const u8) });
        assert_eq!(fw.stored.get().map(|s| s.2), Some(want), "{counts}");
    }
}

/// The turn of a module row with a range below zero steps through zero and clamps at the lower bound (the page's word is a signed halfword).
#[test]
fn a_turn_on_a_row_with_a_negative_range_steps_below_zero() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    own_rows(1);
    DK_SVC_OWNER
        .with(|m| m.steps().set(3, -5 << 8, 5 << 8, 1, 0))
        .unwrap()
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let fw = ReentrantFw::new();
    warm(&fw, v);
    let turn = |counts: i32| [0u32, 0, 0, 3, counts as u32, 0];
    for (value, counts, want) in [(0, -3, -0x100), (-0x400, -6, -0x500), (0xfe00, 3, -0x100)] {
        fw.value.set(value);
        let t = turn(counts);
        assert!(unsafe { row_turn(|_| fw.clone(), v, t.as_ptr() as *const u8) });
        assert_eq!(
            fw.stored.get().map(|s| s.2),
            Some(want),
            "{value:#x} {counts}"
        );
    }
}

/// A held step key makes the turn a p-lock: the stock page records it (the service stores into the base value, which would be a different edit), so the turn passes.
#[test]
fn a_turn_with_a_step_key_held_is_left_to_the_stock_page() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    own_rows(1);
    DK_SVC_OWNER
        .with(|m| m.steps().set(3, 0, 15 << 8, 1, 0))
        .unwrap()
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let fw = ReentrantFw::new();
    warm(&fw, v);
    fw.step_held.set(true);
    let t = [0u32, 0, 0, 3, 3, 0];
    assert!(!unsafe { row_turn(|_| fw.clone(), v, t.as_ptr() as *const u8) });
    assert_eq!(fw.stored.get(), None, "the base value is untouched");
    fw.step_held.set(false);
    assert!(unsafe { row_turn(|_| fw.clone(), v, t.as_ptr() as *const u8) });
    assert!(fw.stored.get().is_some(), "released: the service steps it");
}

/// A row that no module owns (a stock row, or a code outside the table) is the stock page's, with another module's rows loaded; a row of any loaded module is stepped by the service.
#[test]
fn a_turn_on_a_stock_row_passes_and_on_any_modules_row_is_stepped() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    // another module (owner 7) has rows loaded
    own_rows(7);
    DK_SVC_OWNER
        .with(|m| m.steps().set(3, 0, 15 << 8, 1, 0))
        .unwrap()
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let fw = ReentrantFw::new();
    let t = [0u32, 0, 0, 3, 3, 0];
    // an encoder the page maps to no parameter, and a code beyond the module rows of the table
    for code in [Some(-1), Some(0x7fff_0000)] {
        fw.code.set(code);
        assert!(
            !unsafe { row_turn(|_| fw.clone(), v, t.as_ptr() as *const u8) },
            "{code:?}"
        );
    }
    assert_eq!(fw.stored.get(), None);
    fw.code.set(None);
    warm(&fw, v);
    assert!(unsafe { row_turn(|_| fw.clone(), v, t.as_ptr() as *const u8) });
    assert!(fw.stored.get().is_some());
}

/// A turn of no counts stores nothing (the row keeps the word it has).
#[test]
fn a_turn_of_no_counts_stores_nothing() {
    let _t = dkrt_test_support::contract::locked();
    let _o = Started::new();
    own_rows(1);
    DK_SVC_OWNER
        .with(|m| m.steps().set(3, 0, 15 << 8, 1, 0))
        .unwrap()
        .unwrap();
    let view = [0u32; 64];
    let v = view.as_ptr() as *const u8;
    let fw = ReentrantFw::new();
    fw.value.set(0x0180);
    let t = [0u32, 0, 0, 3, 0, 0];
    assert!(unsafe { row_turn(|_| fw.clone(), v, t.as_ptr() as *const u8) });
    assert_eq!(fw.stored.get(), None);
}

/// The runtime keeps the selected track after the file is gone, so the stop takes it back: without that a reload left the playhead selected.
#[test]
fn a_stop_of_the_service_clears_the_playhead_selection() {
    let _t = dkrt_test_support::contract::locked();
    let started = Started::new();
    playhead::drawn(0x40, Some(3));
    assert_eq!(playhead::selected(), Some(3));
    drop(started);
    assert_eq!(playhead::selected(), None);
}
