//! The fields of the document that the machine owns, and the one place that keeps them consistent. Every other field is the user's and
//! only the page edits it. The machine fields are `emulator.card.checkpoint`, `emulator.resume`, `emulator.firmware.imageSha256` (and
//! `hardware.lastSeen` and `emulator.card.setUp`, which the page writes; see `MACHINE_PATHS`). A capture writes the first three, and only those; `persist`
//! answers them as they were committed; the page copies them verbatim onto its document.
//!
//! The invariant between them lives in `Machine::captured`, the only constructor of a new set: a running state (`resume`) is the machine
//! state of one card overlay, and it is kept only while the checkpoint still names that overlay.
use super::{Document, emulator::Resume};
use serde::Serialize;
use serde_json::Value;

const CHECKPOINT: &[&str] = &["emulator", "card", "checkpoint"];

/// The one list of machine-owned fields, as paths in the serialized document. `Machine` holds the first three, which a capture writes;
/// `hardware.lastSeen` and `emulator.card.setUp` are written by the page (what the device shows; the card's setup; `create` also writes `setUp` for a card it prepared, which no capture touches). The page keeps the same list
/// (`workspace-document.ts`); `ui/tests/fixtures/workspace-documents.json` pins both. Every other field is the user's.
const MACHINE_PATHS: [&[&str]; 5] = [
    CHECKPOINT,
    &["emulator", "card", "setUp"],
    &["emulator", "resume"],
    &["emulator", "firmware", "imageSha256"],
    &["hardware", "lastSeen"],
];

fn at<'a>(value: &'a mut Value, path: &[&str]) -> Option<&'a mut Value> {
    path.iter().try_fold(value, |at, key| at.get_mut(*key))
}

/// A document without the machine fields: the user's.
fn user_fields(document: &Document) -> Value {
    let mut value = serde_json::to_value(document).unwrap_or(Value::Null);
    for path in MACHINE_PATHS {
        let Some((last, parents)) = path.split_last() else {
            continue;
        };
        if let Some(object) = at(&mut value, parents).and_then(Value::as_object_mut) {
            object.remove(*last);
        }
    }
    value
}

fn checkpoint(document: &Document) -> Option<Value> {
    let mut value = serde_json::to_value(document).ok()?;
    at(&mut value, CHECKPOINT).map(Value::take)
}

/// "User edited": the user's fields differ. It drives the Edited marker (the page's `changed()` is the same rule).
pub(crate) fn user_edited(a: &Document, b: &Document) -> bool {
    user_fields(a) != user_fields(b)
}

/// "Newer copy": the two differ in work that counts: the user's fields differ, or the card moved on (the checkpoint differs). The running state,
/// the image pin and `lastSeen` do not count. It drives the recovery offer and the quit's keep-or-skip, so card-only work is never lost.
pub(crate) fn newer(a: &Document, b: &Document) -> bool {
    user_edited(a, b) || checkpoint(a) != checkpoint(b)
}

/// The snapshot pair a capture brought: what a `Resume` is made of, before it is tied to an overlay.
pub(crate) struct Taken {
    pub(crate) token: String,
    pub(crate) main: String,
    pub(crate) core: String,
    pub(crate) saved_ms: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Machine {
    checkpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resume: Option<Resume>,
    image_sha256: Option<String>,
}

impl Machine {
    /// The fields as they are in a document.
    pub(super) fn new(
        checkpoint: Option<String>,
        resume: Option<Resume>,
        image_sha256: Option<String>,
    ) -> Self {
        Self {
            checkpoint,
            resume,
            image_sha256,
        }
    }

    /// The fields after a capture of the card: its overlay (`checkpoint`, none for a card with no writes), the image it runs, and the
    /// snapshot pair when the capture brought one. A new pair belongs to the new overlay. With none, the earlier running state stays only
    /// while the overlay is the one it was saved with: an overlay that moved the card on leaves it behind. A card that does not run the
    /// document's runtime and DSP choices (`runs_choices` false) keeps its checkpoint and no running state: the next start is a cold
    /// boot from the checkpoint.
    pub(crate) fn captured(
        prior: &Machine,
        image: String,
        runs_choices: bool,
        checkpoint: Option<String>,
        snapshot: Option<Taken>,
    ) -> Self {
        let resume = match snapshot {
            _ if !runs_choices => None,
            Some(t) => Some(Resume::new(
                checkpoint.clone(),
                t.token,
                t.main,
                t.core,
                t.saved_ms,
            )),
            None => prior
                .resume
                .clone()
                .filter(|resume| resume.overlay() == checkpoint.as_deref()),
        };
        Self {
            checkpoint,
            resume,
            image_sha256: Some(image),
        }
    }

    pub(super) fn into_parts(self) -> (Option<String>, Option<Resume>, Option<String>) {
        (self.checkpoint, self.resume, self.image_sha256)
    }
}
