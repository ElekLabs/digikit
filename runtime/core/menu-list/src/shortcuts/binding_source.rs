//! [`BindingSource`]: what the SHORTCUTS page asks of the world, passed in as an effect. The page decides; the source knows the actions, their keys and marks, captures the next chord and
//! changes bindings.

use dkrt_sdk::key_pair::KeyPair;

/// The identity of an action across rebuilds of the list (the action's hash in the binding list).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionId(pub u32);

/// One action as the source lists it: its keys now and the facts the page marks it with. The source lists actions grouped by module, in module load order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionRow<'a> {
    pub id: ActionId,
    pub module: &'a str,
    pub label: &'a str,
    pub keys: KeyPair,
    /// The module that holds these keys when another owner does (the first in load order wins): this action does not fire.
    pub clashed_by: Option<&'a str>,
    /// How many other modules also hold keys that clash with this action's (a key group can overlap several modules); 0 when `clashed_by` is `None` or the only one.
    pub clashed_by_more: usize,
    /// The action works on one page only (a scope), not everywhere.
    pub page_only: bool,
    /// The keys are the user's, not the module's default.
    pub changed: bool,
}

/// The data and effects of the page. A fake serves the tests and the stories; the real one asks the shortcuts service and the binding list. Every verb is safe to repeat.
pub trait BindingSource {
    /// The number of actions.
    fn len(&self) -> usize;

    /// Whether there are no actions.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Action `index` (0 to `len() - 1`).
    fn action(&self, index: usize) -> ActionRow<'_>;

    /// Starts capturing: the next chord the user completes is reported by [`take_captured`](Self::take_captured) and does not fire anything. Arming twice is arming once.
    fn capture_next(&mut self);

    /// Ends capturing without a result.
    fn cancel_capture(&mut self);

    /// The captured chord, once: it is handed out once and capturing has ended.
    fn take_captured(&mut self) -> Option<KeyPair>;

    /// Gives action `id` the keys `keys`. An action that is gone is left alone.
    fn rebind(&mut self, id: ActionId, keys: KeyPair);

    /// Gives action `id` its module's default keys back.
    fn reset(&mut self, id: ActionId);

    /// What the firmware does on `keys` when they are a stock combination.
    fn stock_action(&self, keys: &KeyPair) -> Option<&str>;

    /// Asks the user, through the stock confirm, whether to keep `keys`, a stock combination (the question names what it does on stock). The answer comes back through
    /// [`ShortcutsPage::answer`](crate::shortcuts::ShortcutsPage::answer); a confirm that cannot open now (another dialog is open) is answered NO.
    fn confirm_stock(&mut self, keys: &KeyPair);
}
