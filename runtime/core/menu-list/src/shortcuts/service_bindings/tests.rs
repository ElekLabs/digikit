extern crate std;

use super::ServiceBindings;
use crate::shortcuts::{
    ActionId, BindingSource, Captured, Chord, LinkError, Note, PageAction, Refused, ResidentLink,
    SaveRefusal, Scope, ShortcutsPage, WrittenStores, MODULE_NAME_BYTES,
};
use core::ffi::CStr;
use dkcontrols::{Control, ControlEvent, EventFlags};
use dkrt_abi::binding::TargetId;
use dkrt_abi::provider::query_list::{ListItem, ListReply, ListRequest, Q_LIST};
use dkrt_abi::provider::shortcuts_wire::*;
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;
use dkrt_sdk::{keys, E_MISSING, E_NOT_FOUND};
use std::vec::Vec;

/// One action as the service holds it.
#[derive(Clone)]
struct Listed {
    consumer: u8,
    id: u32,
    label: &'static str,
    scope: u32,
    keys: Option<(u8, u8, u8)>,
    keeper: Option<(u8, u32)>,
}

impl Listed {
    fn body(&self) -> Vec<u8> {
        let mut b = std::vec![0u8; BODY_BYTES];
        b[ACTION_ID..ACTION_LABEL].copy_from_slice(&self.id.to_be_bytes());
        b[ACTION_LABEL..ACTION_LABEL + self.label.len()].copy_from_slice(self.label.as_bytes());
        b[ACTION_SCOPE..HOLD].copy_from_slice(&self.scope.to_be_bytes());
        if let Some((hold, first, count)) = self.keys {
            b[HOLD..PRESS_FIRST].copy_from_slice(&u16::from(hold).to_be_bytes());
            b[PRESS_FIRST..PRESS_COUNT].copy_from_slice(&u16::from(first).to_be_bytes());
            b[PRESS_COUNT] = count;
            b[FLAGS] = FLAG_BOUND;
        }
        if let Some((owner, action)) = self.keeper {
            b[FLAGS] |= FLAG_CLASHED;
            b[KEEPER_OWNER] = owner;
            b[KEEPER_ACTION..LAYER].copy_from_slice(&action.to_be_bytes());
        }
        b
    }
}

/// One change asked of the user's bindings: the scope and source, or `None` for a reset.
type Saved = Option<(Scope, [u8; 4])>;

/// The service and the package's tables, played as a link.
struct FakeLink {
    actions: Vec<Listed>,
    modules: Vec<(u8, &'static str)>,
    /// The capture report the service answers (`None`: a failing query).
    report: Option<[u8; CAPTURE_REPLY_BYTES]>,
    refuse_commands: bool,
    down: bool,
    commands: Vec<(u32, Vec<u8>)>,
    list_calls: usize,
    revision: u32,
    device: u32,
    /// The questions asked, and whether the confirm can open.
    asked: Vec<(std::string::String, std::string::String)>,
    refuse_confirm: bool,
    /// The changes asked of the user's bindings.
    saved: Vec<(TargetId, Saved)>,
    refuse_save: Option<SaveRefusal>,
    record_off: bool,
}

impl FakeLink {
    fn new(actions: Vec<Listed>) -> FakeLink {
        FakeLink {
            actions,
            modules: std::vec![(0, "track"), (1, "mantra"), (2, "lfo")],
            report: None,
            refuse_commands: false,
            down: false,
            commands: Vec::new(),
            list_calls: 0,
            revision: 0,
            device: dkrt_abi::profiles::ALL[0].id,
            asked: Vec::new(),
            refuse_confirm: false,
            saved: Vec::new(),
            refuse_save: None,
            record_off: false,
        }
    }

    fn report(phase: u8, keys: (u8, u8, u8)) -> [u8; CAPTURE_REPLY_BYTES] {
        let mut r = [0u8; CAPTURE_REPLY_BYTES];
        r[CAPTURE_PHASE] = phase;
        r[CAPTURE_HOLD..CAPTURE_PRESS_FIRST].copy_from_slice(&u16::from(keys.0).to_be_bytes());
        r[CAPTURE_PRESS_FIRST..CAPTURE_PRESS_COUNT]
            .copy_from_slice(&u16::from(keys.1).to_be_bytes());
        r[CAPTURE_PRESS_COUNT] = keys.2;
        r[CAPTURE_SOURCE..].copy_from_slice(&[0, keys.0, 0, keys.1]);
        r
    }
}

impl ResidentLink for FakeLink {
    fn can_save(&self) -> bool {
        !self.record_off
    }

    fn has_project(&self) -> bool {
        true
    }

    fn rebind(
        &mut self,
        target: TargetId,
        scope: Scope,
        source: [u8; 4],
    ) -> Result<WrittenStores, SaveRefusal> {
        self.saved.push((target, Some((scope, source))));
        self.refuse_save.map_or(Ok(WrittenStores::of(scope)), Err)
    }

    fn reset(&mut self, target: TargetId) -> Result<WrittenStores, SaveRefusal> {
        self.saved.push((target, None));
        self.refuse_save.map_or(Ok(WrittenStores::NONE), Err)
    }

    fn device_id(&self) -> u32 {
        self.device
    }

    fn confirm(&mut self, title: &CStr, text: &CStr) -> Result<(), Refused> {
        if self.refuse_confirm {
            return Err(Refused);
        }
        let line = |l: &CStr| std::string::String::from(l.to_str().unwrap());
        self.asked.push((line(title), line(text)));
        Ok(())
    }

    fn query(&mut self, op: u32, request: &[u8], reply: &mut [u8]) -> Result<usize, LinkError> {
        if self.down {
            return Err(E_MISSING);
        }
        match op {
            Q_LIST => {
                self.list_calls += 1;
                let bodies: Vec<Vec<u8>> = self.actions.iter().map(Listed::body).collect();
                let items = self.actions.iter().zip(&bodies).map(|(a, body)| ListItem {
                    key: 0,
                    kind: LIST_KIND_ACTION,
                    consumer: a.consumer,
                    body,
                });
                let req = ListRequest::parse(request).unwrap();
                ListReply::new(reply).unwrap().fill(&req, items)
            }
            Q_REVISION => {
                reply[..REVISION_REPLY_BYTES].copy_from_slice(&self.revision.to_be_bytes());
                Ok(REVISION_REPLY_BYTES)
            }
            Q_CAPTURE => {
                let r = self.report.ok_or(E_NOT_FOUND)?;
                reply[..CAPTURE_REPLY_BYTES].copy_from_slice(&r);
                Ok(CAPTURE_REPLY_BYTES)
            }
            _ => Err(E_NOT_FOUND),
        }
    }

    fn command(&mut self, op: u32, request: &[u8]) -> Result<(), LinkError> {
        self.commands.push((op, request.to_vec()));
        if self.refuse_commands {
            return Err(E_NOT_FOUND);
        }
        Ok(())
    }

    fn module_name(&self, record: u8, out: &mut [u8; MODULE_NAME_BYTES]) -> bool {
        let Some((_, name)) = self.modules.iter().find(|(r, _)| *r == record) else {
            return false;
        };
        out[..name.len()].copy_from_slice(name.as_bytes());
        true
    }
}

const FUNC: u8 = keys::FUNC as u8;
const TRK: u8 = keys::TRK as u8;
const TRIG1: u8 = keys::TRIG1 as u8;

/// Module records 0, 1 and 2 (the service names them 1, 2, 3): 20 actions, more than one page of the list.
fn many() -> Vec<Listed> {
    let mut v = std::vec![
        Listed {
            consumer: 1,
            id: 10,
            label: "next",
            scope: 0,
            keys: Some((FUNC, keys::RIGHT as u8, 1)),
            keeper: None
        },
        Listed {
            consumer: 1,
            id: 11,
            label: "solo",
            scope: 0,
            keys: Some((TRK, TRIG1, 16)),
            keeper: None
        },
        Listed {
            consumer: 2,
            id: 20,
            label: "next",
            scope: 7,
            keys: Some((FUNC, keys::RIGHT as u8, 1)),
            keeper: Some((1, 10))
        },
        Listed {
            consumer: 2,
            id: 21,
            label: "unbound",
            scope: 0,
            keys: None,
            keeper: None
        },
    ];
    for i in 0..16 {
        v.push(Listed {
            consumer: 3,
            id: 100 + i,
            label: "shape",
            scope: 0,
            keys: Some((FUNC, TRIG1 + i as u8, 1)),
            keeper: None,
        });
    }
    v
}

fn open(actions: Vec<Listed>) -> ServiceBindings<FakeLink> {
    ServiceBindings::open(FakeLink::new(actions)).unwrap()
}

#[test]
fn a_list_of_several_pages_is_decoded_into_rows() {
    let s = open(many());
    assert!(s.link.list_calls > 1, "the list pages");
    assert_eq!(s.len(), 20);
    let a = s.action(0);
    assert_eq!((a.module, a.label), ("track", "next"));
    assert_eq!(
        a.keys,
        KeyPair::new(FUNC, KeyRange::single(keys::RIGHT as u8))
    );
    assert_eq!(a.clashed_by, None);
    assert!(!a.page_only && !a.changed);
    // a key group keeps its range
    assert_eq!(
        s.action(1).keys,
        KeyPair::new(TRK, KeyRange::new(TRIG1, 16))
    );
    // a clash names the module that keeps the keys; a page scope marks the action
    let b = s.action(2);
    assert_eq!(
        (b.module, b.clashed_by, b.page_only),
        ("mantra", Some("track"), true)
    );
    // an action with no keys has none
    assert_eq!(s.action(3).keys, KeyPair::none());
    assert_eq!(s.action(19).module, "lfo");
    // the same label in two modules is two actions
    assert_ne!(s.action(0).id, s.action(2).id);
}

#[test]
fn an_unloaded_service_is_no_source() {
    let mut link = FakeLink::new(many());
    link.down = true;
    assert_eq!(ServiceBindings::open(link).err(), Some(E_MISSING));
}

#[test]
fn the_list_is_read_again_only_when_its_revision_moved() {
    let mut page = ShortcutsPage::new(open(many()));
    let calls = page.source().link.list_calls;
    assert!(!page.poll());
    assert_eq!(page.source().link.list_calls, calls, "nothing moved");
    assert_eq!(page.count(), 3);

    let link = page.source_mut().link_mut();
    link.actions.retain(|a| a.consumer != 3);
    link.revision += 1;
    assert!(page.poll());
    assert_eq!(page.count(), 2);
    assert_eq!(page.source().len(), 4);
}

#[test]
fn a_list_that_cannot_be_read_again_stays_as_it_was() {
    let mut s = open(many());
    s.link_mut().down = true;
    assert!(!s.sync());
    assert_eq!(s.len(), 20);
    // a list that outgrew the page: the old one stays, whole
    s.link_mut().down = false;
    s.link.actions = many().into_iter().cycle().take(MAX_ACTIONS + 1).collect();
    s.link.revision += 1;
    assert!(!s.sync());
    assert_eq!(s.len(), 20);
    assert_eq!(s.action(19).module, "lfo");
}

#[test]
fn capture_names_the_module_and_the_action_and_cancel_ends_it() {
    let mut s = open(many());
    let id = s.action(2).id;
    assert_eq!(s.capture_next(id), Ok(()));
    assert_eq!(
        s.link.commands,
        [(C_CAPTURE_NEXT, std::vec![2, 0, 0, 0, 0, 0, 0, 20])]
    );
    s.cancel_capture();
    assert_eq!(s.link.commands[1], (C_CANCEL_CAPTURE, Vec::new()));
}

#[test]
fn a_capture_the_service_refuses_or_an_action_that_is_gone_is_refused() {
    let mut s = open(many());
    assert_eq!(s.capture_next(ActionId(99)), Err(Refused));
    assert!(s.link.commands.is_empty());
    s.link.refuse_commands = true;
    let id = s.action(0).id;
    assert_eq!(s.capture_next(id), Err(Refused));
}

#[test]
fn the_captured_chord_is_read_once_and_frees_the_capture() {
    let mut s = open(many());
    s.link.report = Some(FakeLink::report(phase::WAITING, (0, 0, 0)));
    assert_eq!(s.take_captured(), Captured::Pending);
    assert!(s.link.commands.is_empty());
    s.link.report = Some(FakeLink::report(phase::CAPTURED, (FUNC, TRIG1, 1)));
    assert_eq!(
        s.take_captured(),
        Captured::Chord(Chord {
            keys: KeyPair::new(FUNC, KeyRange::single(TRIG1)),
            source: [0, FUNC, 0, TRIG1]
        })
    );
    assert_eq!(s.link.commands, [(C_CANCEL_CAPTURE, Vec::new())]);
    // a group chord keeps its count
    s.link.report = Some(FakeLink::report(phase::CAPTURED, (TRK, TRIG1, 16)));
    assert_eq!(
        s.take_captured(),
        Captured::Chord(Chord {
            keys: KeyPair::new(TRK, KeyRange::new(TRIG1, 16)),
            source: [0, TRK, 0, TRIG1]
        })
    );
}

#[test]
fn a_cancelled_idle_or_unreadable_capture_ends_without_a_chord() {
    for report in [
        Some(FakeLink::report(phase::CANCELLED, (0, 0, 0))),
        Some(FakeLink::report(phase::IDLE, (0, 0, 0))),
        None,
    ] {
        let mut s = open(many());
        s.link.report = report;
        assert_eq!(s.take_captured(), Captured::Ended);
    }
}

fn chord_of_trig() -> Chord {
    Chord {
        keys: KeyPair::new(FUNC, KeyRange::single(TRIG1)),
        source: [0, FUNC, 0, TRIG1],
    }
}

#[test]
fn a_change_names_the_module_and_action_by_their_hashes_and_is_read_again_when_the_service_has_it()
{
    let mut s = open(many());
    let id = s.action(0).id;
    let name = s.action(0).module;
    let target = TargetId::new(dkheader::name_hash_bytes(name.as_bytes()), 10);
    let lists = s.link.list_calls;
    assert_eq!(
        s.rebind(id, chord_of_trig(), Scope::Project),
        Ok(WrittenStores::of(Scope::Project))
    );
    assert_eq!(
        s.link.saved,
        [(target, Some((Scope::Project, [0, FUNC, 0, TRIG1])))]
    );
    assert!(s.link.commands.is_empty());
    assert!(!s.sync(), "the service has not ticked yet");
    s.link.revision += 1;
    assert!(s.sync());
    assert!(s.link.list_calls > lists);
    assert_eq!(s.reset(id), Ok(WrittenStores::NONE));
    assert_eq!(s.link.saved[1], (target, None));
}

#[test]
fn a_refused_change_is_passed_on_and_a_gone_action_is_not_asked_for() {
    let mut s = open(many());
    let id = s.action(0).id;
    assert_eq!(
        s.rebind(ActionId(99), chord_of_trig(), Scope::Device),
        Err(SaveRefusal::ModuleGone)
    );
    assert!(s.link.saved.is_empty());
    s.link.refuse_save = Some(SaveRefusal::Newer);
    assert_eq!(
        s.rebind(id, chord_of_trig(), Scope::Device),
        Err(SaveRefusal::Newer)
    );
    assert_eq!(s.reset(id), Err(SaveRefusal::Newer));
    assert!(s.link.commands.is_empty());
}

#[test]
fn the_page_offers_no_recording_while_the_device_record_is_off() {
    let mut link = FakeLink::new(many());
    link.record_off = true;
    link.report = Some(FakeLink::report(phase::CAPTURED, (FUNC, TRIG1, 1)));
    let mut page = ShortcutsPage::new(ServiceBindings::open(link).unwrap());
    let key = |c: Control, bits: u8| ControlEvent::key(c, EventFlags::from_bits(bits));
    let tap = |p: &mut ShortcutsPage<ServiceBindings<FakeLink>>, c: Control| {
        p.input(0, &key(c, EventFlags::DOWN));
        p.input(0, &key(c, EventFlags::TAP))
    };
    tap(&mut page, Control::Yes);
    assert_eq!(tap(&mut page, Control::Yes), PageAction::Consumed);
    assert_eq!(page.note(), Note::None);
    assert!(page.source_mut().link_mut().commands.is_empty());
}

#[test]
fn a_stock_combination_is_asked_about_by_its_name_and_free_keys_are_not() {
    let mut source = open(many());
    let pair = |hold: u32, press: u32| KeyPair::new(hold as u8, KeyRange::single(press as u8));
    let save = pair(keys::FUNC, keys::SETTINGS);
    assert_eq!(source.stock_action(&save), Some("SAVE PROJECT"));
    assert_eq!(source.confirm_stock(&save), Ok(()));
    assert_eq!(
        source.confirm_stock(&pair(keys::TRK, keys::SETTINGS)),
        Err(Refused)
    );
    assert_eq!(
        source.link_mut().asked,
        [("USED BY SAVE PROJECT".into(), "USE ANYWAY?".into())]
    );
    source.link_mut().refuse_confirm = true;
    assert_eq!(source.confirm_stock(&save), Err(Refused));
}
