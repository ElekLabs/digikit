//! The shortcuts service on the shared platform table `key_subscribers` (docs/plans/extensibility.md, section 7): its one row, its `Q_LIST` of the actions with the module that
//! declared each, across a module reload and a service reload, started as the runtime starts it (the handle only inside `start_in`) over the fake table.
use dkrt_abi::binding::{ActionRow, BindingRow, SourceKind, TargetId};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_abi::provider::name_hash;
use dkrt_abi::provider::query_list::{ListItems, ListRequest, ANY_KIND, CURSOR_END, Q_LIST};
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_svc_shortcuts::command::{C_CANCEL_CAPTURE, C_CAPTURE_NEXT};
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::query::{CaptureReply, LIST_KIND_ACTION, Q_CAPTURE};
use dkrt_svc_shortcuts::shortcuts::Shortcuts;
use dkrt_svc_shortcuts::subscription::{KeyRoutine, TABLE};
use dkrt_tables::{Quiet, Readers, TableDesc};
use dkrt_test_support::contract::locked;
use dkrt_test_support::{Driver, FakeCore, ProviderDriver, Recipe, RowBuilder, SERVICE_PACKAGE};

const ROUTINE: u32 = 0x4012_3450;
const ROWS: u16 = 4;

struct Routine;

impl KeyRoutine for Routine {
    fn address() -> u32 {
        ROUTINE
    }

    fn top_page<C: CoreApi>(_core: &C) -> Option<TopPage> {
        TOP.get()
    }
}

thread_local! {
    /// The page core/ui answers with (a test thread has its own); None: no module page is on top.
    static TOP: core::cell::Cell<Option<TopPage>> = const { core::cell::Cell::new(None) };
}

struct ShortcutsRecipe;

impl Recipe for ShortcutsRecipe {
    type P = Shortcuts<Routine>;
    const NAME: &'static str = "shortcuts";
    fn parts(b: RowBuilder<Self::P>) -> RowBuilder<Self::P> {
        b.tick().query().command()
    }
}

type Driven = ProviderDriver<ShortcutsRecipe>;

/// The image has the shared table with its vacant value null, and a second service already holds a row of it (it keeps its row whatever the shortcuts service does).
fn core_with_the_table() -> FakeCore {
    let core = FakeCore::new();
    let desc = TableDesc::new(name_hash(TABLE), ROWS, 0, Readers::UI, 1, 0, &[4]).unwrap();
    core.set_tables(&[desc], 0);
    core.tables().begin_start(PackageId(SERVICE_PACKAGE.0 + 1));
    let h = dkrt_abi::core_api::CoreApi::table(&core, name_hash(TABLE));
    assert!(dkrt_abi::core_api::CoreApi::table_hold_free(&core, h as u32, 77, &[0, 0, 0, 9]) >= 0);
    core.tables().end_start();
    core
}

fn column(core: &FakeCore) -> Vec<Vec<u8>> {
    let t = core.tables();
    let d = *t.tables().table(name_hash(TABLE)).unwrap().desc();
    (0..ROWS).map(|r| t.writer().column(&d, r, 0)).collect()
}

/// The actions of the loaded modules as the core lists them: (record + 1, id, hold, press), in load order.
type Loaded = [(u8, &'static str, u32, u32)];

/// The core lists these actions, each with its default key binding, under revision `revision`, and the service reads them.
fn publish(d: &Driven, core: &FakeCore, revision: u32, loaded: &Loaded) {
    let (mut actions, mut bindings) = (vec![], vec![]);
    for &(owner, id, hold, press) in loaded {
        let owner = ModuleOwner::from_id(owner).unwrap();
        let target = TargetId::new(u32::from(owner.id()), name_hash(id));
        let mut label = ActionRow::EMPTY.label;
        label[..id.len()].copy_from_slice(id.as_bytes());
        actions.push(ActionRow {
            target,
            owner,
            scope: 0,
            label,
        });
        let (h, p) = ((hold as u16).to_be_bytes(), (press as u16).to_be_bytes());
        let row = BindingRow {
            source: [h[0], h[1], p[0], p[1]],
            target,
            owner,
            layer: 0,
        };
        bindings.push((SourceKind::KEY.0, row));
    }
    core.set_actions(&actions);
    core.set_bindings(revision, &bindings, None);
    d.with_instance(|s| s.refresh(core));
}

/// `Q_LIST` of the service: (keys, consumer, label).
fn list(d: &Driven, core: &FakeCore) -> Vec<(u32, u8, String)> {
    let mut reply = [0u8; 512];
    let req = ListRequest {
        kind: ANY_KIND,
        cursor: 0,
    }
    .to_bytes();
    let n = unsafe { d.query(core, Q_LIST, &req, &mut reply) };
    assert!(n >= 0, "Q_LIST: {n}");
    let items = ListItems::parse(&reply[..n as usize]).unwrap();
    assert_eq!(items.next_cursor(), CURSOR_END);
    items
        .map(|i| {
            assert_eq!(i.kind, LIST_KIND_ACTION);
            let id = i.body[4..28].split(|&c| c == 0).next().unwrap();
            (i.key, i.consumer, String::from_utf8(id.to_vec()).unwrap())
        })
        .collect()
}

#[test]
fn q_list_names_the_module_of_each_binding_and_follows_a_module_reload() {
    let _lock = locked();
    let core = core_with_the_table();
    let d = <Driven as Driver>::start(&core);
    let all = [(1, "hint", 1, 2), (2, "other", 1, 3), (2, "third", 1, 4)];
    publish(&d, &core, 1, &all);
    let key = |a: u32, b: u32| a << 8 | b;
    assert_eq!(
        list(&d, &core),
        [
            (key(1, 2), 1, "hint".into()),
            (key(1, 3), 2, "other".into()),
            (key(1, 4), 2, "third".into())
        ]
    );
    // module 1 goes down: only module 2's actions are listed; it comes back and is listed again
    publish(&d, &core, 2, &all[1..]);
    assert_eq!(
        list(&d, &core).iter().map(|i| i.1).collect::<Vec<_>>(),
        [2, 2]
    );
    publish(&d, &core, 3, &all);
    assert_eq!(list(&d, &core).len(), 3);
}

#[test]
fn the_service_holds_one_row_of_the_shared_table_from_start_to_stop_and_the_other_services_row_stays(
) {
    let _lock = locked();
    let core = core_with_the_table();
    let routine = ROUTINE.to_be_bytes().to_vec();
    let theirs = vec![0, 0, 0, 9];
    let d = <Driven as Driver>::start(&core);
    assert_eq!(
        column(&core),
        [theirs.clone(), routine.clone(), vec![0; 4], vec![0; 4]]
    );
    // the service stops: the table writes null over its row (the service writes nothing), the row is free after the grace (none: the walk is in the UI task), the other's row is untouched
    core.tables().vacate(SERVICE_PACKAGE, true);
    assert_eq!(core.tables().quiet(SERVICE_PACKAGE), Quiet::Yes);
    d.stop(&core);
    assert_eq!(
        column(&core),
        [theirs.clone(), vec![0; 4], vec![0; 4], vec![0; 4]]
    );
    // the new copy takes a row again, and starts with no binding
    let d = <Driven as Driver>::start(&core);
    assert_eq!(column(&core)[1], routine);
    assert_eq!(list(&d, &core), []);
}

/// `Q_CAPTURE` through the row's query part.
fn capture_state(d: &Driven, core: &FakeCore) -> CaptureReply {
    let mut reply = [0u8; 64];
    let n = unsafe { d.query(core, Q_CAPTURE, &[], &mut reply) };
    assert!(n >= 0, "Q_CAPTURE: {n}");
    CaptureReply::parse(&reply[..n as usize]).unwrap()
}

#[test]
fn the_commands_of_the_row_start_and_end_a_capture_that_the_query_reports() {
    let _lock = locked();
    let core = core_with_the_table();
    let d = <Driven as Driver>::start(&core);
    publish(&d, &core, 1, &[(1, "hint", 1, 2)]);
    assert_eq!(capture_state(&d, &core).phase, 0);
    let mut req = [0u8; 8];
    req[0] = 1;
    req[4..].copy_from_slice(&name_hash("hint").to_be_bytes());
    let mut reply = [0u8; 0];
    // no page on top: the capture is refused and nothing waits
    assert_eq!(
        unsafe { d.command(&core, C_CAPTURE_NEXT, &req, &mut reply) },
        dkrt_sdk::E_CONTEXT
    );
    assert_eq!(capture_state(&d, &core).phase, 0);
    // a module page is on top
    TOP.set(Some(TopPage::new(
        dkrt_sdk::module_owner::ModuleOwner::from_id(1).unwrap(),
        name_hash("page"),
        0,
        0,
        false,
    )));
    assert_eq!(
        unsafe { d.command(&core, C_CAPTURE_NEXT, &req, &mut reply) },
        0
    );
    let waiting = capture_state(&d, &core);
    assert_eq!(
        (waiting.phase, waiting.owner, waiting.action),
        (1, 1, name_hash("hint"))
    );
    // an action nobody declared is refused and the capture waits as it did
    req[4..].copy_from_slice(&name_hash("none").to_be_bytes());
    assert_eq!(
        unsafe { d.command(&core, C_CAPTURE_NEXT, &req, &mut reply) },
        dkrt_sdk::E_NOT_FOUND
    );
    assert_eq!(capture_state(&d, &core), waiting);
    assert_eq!(
        unsafe { d.command(&core, C_CANCEL_CAPTURE, &[], &mut reply) },
        0
    );
    assert_eq!(capture_state(&d, &core).phase, 0);
}

/// The page's link to the real service: the calls the system package makes through `dkrt_service_query` and `dkrt_service_command`, here straight into the driven row, and the module names of
/// the fake core.
struct DrivenLink<'a> {
    d: &'a Driven,
    core: &'a FakeCore,
}

impl dkrt_menu_list::shortcuts::ResidentLink for DrivenLink<'_> {
    fn can_save(&self) -> bool {
        false
    }

    fn has_project(&self) -> bool {
        false
    }

    fn rebind(
        &mut self,
        _target: dkrt_abi::binding::TargetId,
        _scope: dkrt_menu_list::shortcuts::Scope,
        _source: [u8; 4],
    ) -> Result<dkrt_abi::written_stores::WrittenStores, dkrt_menu_list::shortcuts::SaveRefusal>
    {
        Err(dkrt_menu_list::shortcuts::SaveRefusal::Store)
    }

    fn reset(
        &mut self,
        _target: dkrt_abi::binding::TargetId,
    ) -> Result<dkrt_abi::written_stores::WrittenStores, dkrt_menu_list::shortcuts::SaveRefusal>
    {
        Err(dkrt_menu_list::shortcuts::SaveRefusal::Store)
    }

    fn query(&mut self, op: u32, req: &[u8], reply: &mut [u8]) -> Result<usize, i32> {
        let n = unsafe { self.d.query(self.core, op, req, reply) };
        if n < 0 {
            Err(n)
        } else {
            Ok(n as usize)
        }
    }

    fn command(&mut self, op: u32, req: &[u8]) -> Result<(), i32> {
        let n = unsafe { self.d.command(self.core, op, req, &mut []) };
        if n < 0 {
            Err(n)
        } else {
            Ok(())
        }
    }

    fn device_id(&self) -> u32 {
        self.core.device_id()
    }

    fn confirm(
        &mut self,
        _title: &core::ffi::CStr,
        _text: &core::ffi::CStr,
    ) -> Result<(), dkrt_menu_list::shortcuts::Refused> {
        Err(dkrt_menu_list::shortcuts::Refused)
    }

    fn module_name(
        &self,
        record: u8,
        out: &mut [u8; dkrt_menu_list::shortcuts::MODULE_NAME_BYTES],
    ) -> bool {
        let name = unsafe { CoreApi::module_name(self.core, record + 1) };
        if name.is_null() {
            return false;
        }
        let text = unsafe { std::ffi::CStr::from_ptr(name as *const std::ffi::c_char) }.to_bytes();
        if text.is_empty() {
            return false;
        }
        out[..text.len()].copy_from_slice(text);
        true
    }
}

/// The key `key` pressed on the panel: the hold key and then the press key of a chord.
fn press(d: &Driven, key: u32) {
    let panel = dkrt_abi::profiles::ALL[0];
    d.with_instance(|s| {
        s.on_key(
            &panel,
            panel.key_code(key),
            0,
            || TOP.get(),
            |_| dkrt_svc_shortcuts::chords::Precedence::global_only(),
        )
    });
}

#[test]
fn the_page_lists_the_actions_of_the_service_by_module_and_its_source_takes_the_captured_chord() {
    let _lock = locked();
    use dkcontrols::{Control, ControlEvent, EventFlags};
    use dkrt_menu_list::shortcuts::{
        BindingSource, Captured, Note, PageAction, ServiceBindings, ShortcutsPage,
    };
    use dkrt_sdk::keys;

    let mut core = core_with_the_table();
    core.device = dkrt_abi::profiles::ALL[0].id;
    core.load_module(1, b"track");
    core.load_module(2, b"mantra");
    let d = <Driven as Driver>::start(&core);
    let loaded = [
        (1, "next", keys::FUNC, keys::RIGHT),
        (2, "previous", keys::FUNC, keys::LEFT),
        (2, "random", keys::FUNC, keys::DOWN),
    ];
    publish(&d, &core, 1, &loaded);
    let source = ServiceBindings::open(DrivenLink { d: &d, core: &core }).unwrap();
    let mut page = ShortcutsPage::new(source);
    let key = |c: Control, bits: u8| ControlEvent::key(c, EventFlags::from_bits(bits));
    let tap = |p: &mut ShortcutsPage<ServiceBindings<DrivenLink<'_>>>, c: Control| {
        p.input(0, &key(c, EventFlags::DOWN));
        p.input(0, &key(c, EventFlags::TAP))
    };
    // two modules, in load order; the first has one action
    assert_eq!(page.count(), 2);
    assert_eq!(page.open_module_name(), None);
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Changed);
    assert_eq!(page.open_module_name(), Some("track"));
    // the binding list is not there yet, so the service cannot keep a change: YES on the action records nothing
    assert!(!page.source().can_change());
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Consumed);
    assert!(matches!(page.note(), Note::None));
    assert_eq!(capture_state(&d, &core).phase, 0);
    // the capture of the page's source over the service's wire: a module page is on top, because a capture belongs to the page that started it
    TOP.set(Some(TopPage::new(
        dkrt_sdk::module_owner::ModuleOwner::from_id(1).unwrap(),
        name_hash("page"),
        0,
        0,
        false,
    )));
    let id = page.source().action(0).id;
    assert!(page.source_mut().capture_next(id).is_ok());
    assert_eq!(capture_state(&d, &core).phase, 1);
    // the user plays a chord: the service takes it and the page reads it
    press(&d, keys::FUNC);
    assert!(
        matches!(page.source_mut().take_captured(), Captured::Pending),
        "no chord yet"
    );
    press(&d, keys::PLAY);
    let Captured::Chord(chord) = page.source_mut().take_captured() else {
        panic!("the service reports the chord");
    };
    assert_eq!(chord.keys.press().first() as u32, keys::PLAY);
    page.source_mut().cancel_capture();
    assert_eq!(capture_state(&d, &core).phase, 0);
}
