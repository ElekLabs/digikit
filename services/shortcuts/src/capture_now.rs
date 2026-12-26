//! [`CaptureNow`]: where the capture stands and the chord it took, with the checks the service makes on it, read when asked (the checks are made on the bindings as they are now, not
//! when the chord was pressed). The one reading of a capture: `Q_CAPTURE` puts it on the wire and `dk_shortcuts_capture_result` gives it to a module.
use crate::bindings::ChordCheck;
use crate::chords::CapturePhase;
use crate::key_pair::KeyPair;
use crate::shortcuts::Shortcuts;
use crate::subscription::KeyRoutine;
use dkrt_abi::binding::ActionInfo;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::platform::DeviceProfile;
use dkrt_abi::profiles::KEY_GROUP_BASE;
use dkrt_sdk::OK;

/// The capture as it is now.
pub(crate) struct CaptureNow {
    pub(crate) phase: CapturePhase,
    /// The module record + 1 and the action id the capture is for; 0 when idle.
    pub(crate) owner: u8,
    pub(crate) action: u32,
    /// The chord, once it is captured.
    pub(crate) chord: Option<CapturedChord>,
}

/// A captured chord.
pub(crate) struct CapturedChord {
    pub(crate) keys: KeyPair,
    pub(crate) check: ChordCheck,
    /// The chord as a key binding's source (a range of keys is named by its key group).
    pub(crate) source: [u8; 4],
}

impl CaptureNow {
    pub(crate) fn of<C: CoreApi, R: KeyRoutine>(core: &C, s: &Shortcuts<R>) -> CaptureNow {
        let capture = s.chords().capture();
        let target = capture.target();
        let chord = capture.keys().zip(target).map(|(keys, t)| {
            let mut info = ActionInfo::EMPTY;
            // an action that is gone has no scope to clash in; the capture ends at the next rebuild
            let scope = match core.action(t.target, &mut info) {
                OK => info.scope,
                _ => 0,
            };
            let profile = DeviceProfile::by_id(core.device_id());
            let check = s
                .bindings()
                .check(profile.as_ref(), keys, t.owner, t.target.item.0, scope);
            CapturedChord {
                keys,
                check,
                source: source_of(profile.as_ref(), keys),
            }
        });
        CaptureNow {
            phase: capture.phase(),
            owner: target.map_or(0, |t| t.owner),
            action: target.map_or(0, |t| t.target.item.0),
            chord,
        }
    }
}

/// The source of a key binding for `keys`: the hold key and the press key, or for a range the key group of the device that has it.
fn source_of(profile: Option<&DeviceProfile>, keys: KeyPair) -> [u8; 4] {
    let range = keys.press();
    let group = profile.filter(|_| range.count() > 1).and_then(|p| {
        p.key_groups
            .iter()
            .position(|g| g.first == range.first() && g.count == range.count())
    });
    let press = group.map_or(u32::from(range.first()), |i| KEY_GROUP_BASE + 1 + i as u32);
    let (h, p) = (
        u16::from(keys.hold()).to_be_bytes(),
        (press as u16).to_be_bytes(),
    );
    [h[0], h[1], p[0], p[1]]
}
