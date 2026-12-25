//! [`BindingSource`]: what the SHORTCUTS page asks of the world, passed in as an effect. The page decides; the source knows the actions, their keys and marks, captures the next chord and
//! changes bindings.

pub use dkrt_abi::save_refusal::SaveRefusal;
pub use dkrt_abi::settings_scope::Scope;
pub use dkrt_abi::written_stores::WrittenStores;
use dkrt_sdk::key_pair::KeyPair;

/// The identity of an action across rebuilds of the list: the module that declares it and the action's id hash (two modules may declare the same id).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionId(pub u64);

/// The identity of a module across rebuilds of the list, for as long as it stays loaded (a reload keeps it): its place in the runtime, not its name text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleKey(pub u8);

/// A chord the user completed: its keys for the screen, and the source of a key binding as the service reported it. The page passes the source back and never makes one of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub keys: KeyPair,
    pub source: [u8; 4],
}

/// What [`BindingSource::take_captured`] found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Captured {
    /// Still waiting for a chord.
    Pending,
    /// The chord the user completed.
    Chord(Chord),
    /// Capturing ended with no chord.
    Ended,
}

/// Something the source did not do (a capture or a confirm it cannot start): nothing changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

/// One action as the source lists it: its keys now and the facts the page marks it with. The source lists actions grouped by module, in module load order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionRow<'a> {
    pub id: ActionId,
    /// The module that declares the action.
    pub module_key: ModuleKey,
    /// Its name, for the screen.
    pub module: &'a str,
    pub label: &'a str,
    pub keys: KeyPair,
    /// The module that holds these keys when another owner does (the first in load order wins): this action does not fire.
    pub clashed_by: Option<&'a str>,
    /// The action works on one page only (a scope), not everywhere.
    pub page_only: bool,
    /// The keys are the user's, not the module's default.
    pub changed: bool,
    /// A binding of the action has no room in the shortcuts' table: it does not fire.
    pub dropped: bool,
}

/// The data and effects of the page. A fake serves the tests and the stories; the real one asks the shortcuts service and the binding list. Every verb is safe to repeat.
pub trait BindingSource {
    /// Takes in what changed outside the page (a module came or went): true when the list is a new one. The page asks on every draw; with nothing changed the answer is false and nothing is
    /// read. A list that cannot be read is left as it was.
    fn sync(&mut self) -> bool;

    /// The number of actions.
    fn len(&self) -> usize;

    /// Whether there are no actions.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Action `index` (0 to `len() - 1`).
    fn action(&self, index: usize) -> ActionRow<'_>;

    /// Whether a change can be kept now: the shortcuts service can record keys and the device record is on. While it is false the page offers no recording and no reset, and the
    /// source is never asked to capture, rebind or reset.
    fn can_change(&self) -> bool;

    /// Whether a project service is there, so that a change can be for this project alone. Without one the page asks no scope and saves for every project.
    fn has_project(&self) -> bool;

    /// Starts capturing keys for action `id`: the next chord the user completes is reported by [`take_captured`](Self::take_captured) and does not fire anything. Arming twice is arming once.
    /// Refused for an action that no key can fire or that is gone; the source is then as it was.
    fn capture_next(&mut self, id: ActionId) -> Result<(), Refused>;

    /// Ends capturing without a result.
    fn cancel_capture(&mut self);

    /// What the capture has now: nothing yet, the chord (handed out once; capturing has ended), or an end without a chord (the source's own NO, or a capture that is gone).
    fn take_captured(&mut self) -> Captured;

    /// Gives action `id` the keys of `chord`, in this project or in every project, and says which stores were written. A refusal says why and changes nothing.
    fn rebind(
        &mut self,
        id: ActionId,
        chord: Chord,
        scope: Scope,
    ) -> Result<WrittenStores, SaveRefusal>;

    /// Gives action `id` its module's default keys back, in the scope that decides them. A refusal says why and changes nothing.
    fn reset(&mut self, id: ActionId) -> Result<WrittenStores, SaveRefusal>;

    /// What the firmware does on `keys` when they are a stock combination.
    fn stock_action(&self, keys: &KeyPair) -> Option<&str>;

    /// Asks the user, through the stock confirm, whether to keep `keys`, a stock combination (the question names what it does on stock). The answer comes back through
    /// [`ShortcutsPage::answer`](crate::shortcuts::ShortcutsPage::answer). Refused when the confirm cannot open (another dialog is open, or the source has none): no answer comes, and the
    /// page drops the keys and says so.
    fn confirm_stock(&mut self, keys: &KeyPair) -> Result<(), Refused>;
}
