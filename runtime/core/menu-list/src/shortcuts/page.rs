//! [`ShortcutsPage`]: the one owner of the state of DIGIKIT > SHORTCUTS: the level the user is on (the modules, or the actions of one module), the list of each level ([`LevelList`], which owns its selected row) and what the page is doing (browsing,
//! capturing keys, waiting for the answer to a confirm of a stock combination). The actions, their keys and marks, the capture, the confirm and the changes belong to the [`BindingSource`] passed in;
//! the page keeps none of them, so it reads the source again whenever it draws.

mod input;
mod query;

use super::level_list::LevelList;
use super::{
    module_count, module_of, module_span, ActionId, BindingSource, Captured, Chord, Level,
    ModuleKey, PageAction, SaveRefusal, Scope, WrittenStores,
};
use core::ops::Range;
use dkcontrols::{ChordSink, ListCursor};

/// The rows of the question where to save, in their order.
const SCOPES: [(Scope, &str); 2] = [
    (Scope::Device, "EVERY PROJECT"),
    (Scope::Project, "THIS PROJECT"),
];

#[cfg(test)]
mod tests;

/// What the page is doing.
#[derive(Clone, Copy, Debug)]
enum Mode {
    Browsing,
    /// A capture was refused: browsing, with the bottom line saying so until the next key.
    Refused,
    /// A change was not saved (the source kept nothing): browsing, with the bottom line saying why until the next key.
    NotSaved(SaveRefusal),
    /// A change wrote the project's store: browsing, with the bottom line asking to save the project until the next key.
    SaveProject,
    /// Waiting for the source to report the new keys of this action.
    Capturing(ActionId),
    /// The captured keys are a stock combination and the source was asked to confirm: [`answer`](ShortcutsPage::answer) decides.
    Confirming {
        action: ActionId,
        chord: Chord,
    },
    /// The list asks where to save the captured keys ([`SCOPES`]).
    Choosing {
        action: ActionId,
        chord: Chord,
    },
}

impl Mode {
    /// The page after a change, saved or reset: the one rule for what the bottom line says of it. A refusal says why; a change that wrote the project's store lasts only with
    /// the project saved; one on the device alone says nothing.
    fn after(change: Result<WrittenStores, SaveRefusal>) -> Mode {
        match change {
            Err(why) => Mode::NotSaved(why),
            Ok(written) if written.has(Scope::Project) => Mode::SaveProject,
            Ok(_) => Mode::Browsing,
        }
    }
}

/// The page over a source of bindings. Verbs: [`input`](Self::input) for a key or the encoder and [`poll`](Self::poll) for what happened outside the page (a module that came or went, the captured
/// chord); the queries (`level`, `count`, `cursor`, `row`, `note`) are what the screen draws.
pub struct ShortcutsPage<S: BindingSource> {
    source: S,
    level: Level,
    /// The list of modules; on the second level its selected row is the open module, so going back finds it there.
    modules: LevelList,
    /// The list of the actions of the open module (made again each time a module opens).
    actions: LevelList,
    /// The list of the question where to save (made again each time it is asked).
    scopes: LevelList,
    /// The action under the cursor of the second level as the page last saw it: the source may change before the page reads it again, and the cursor follows this action.
    anchor: Option<ActionId>,
    /// The same for the module under the cursor of the list of modules (the open one, on the second level).
    module_anchor: Option<ModuleKey>,
    mode: Mode,
    /// The rows the box of the list holds, as the last draw reported them ([`set_shown`](Self::set_shown)). A key can arrive before the first draw: until then it is the stock list's window.
    shown: usize,
}

impl<S: BindingSource> ShortcutsPage<S> {
    /// A page on the first module of `source`'s actions.
    pub fn new(source: S) -> ShortcutsPage<S> {
        let mut page = ShortcutsPage {
            source,
            level: Level::Modules,
            modules: LevelList::new(0, ListCursor::STOCK_VISIBLE),
            actions: LevelList::new(0, ListCursor::STOCK_VISIBLE),
            scopes: LevelList::new(SCOPES.len(), ListCursor::STOCK_VISIBLE),
            anchor: None,
            module_anchor: None,
            mode: Mode::Browsing,
            shown: ListCursor::STOCK_VISIBLE,
        };
        page.refresh();
        page
    }

    /// A page on the first module of a source that `init_source` writes into the page's own storage: the page is built in `slot`, so no page-sized value is ever on the stack. On an error
    /// `init_source` left nothing in its slot and so does the page.
    ///
    /// # Safety
    /// `slot` is valid for writes and aligned; on `Ok` it holds a page the caller drops in place. `init_source` writes a whole source into the pointer it is given, or returns an error and writes nothing it keeps.
    pub unsafe fn init<E>(
        slot: *mut ShortcutsPage<S>,
        init_source: impl FnOnce(*mut S) -> Result<(), E>,
    ) -> Result<(), E> {
        init_source(core::ptr::addr_of_mut!((*slot).source))?;
        core::ptr::addr_of_mut!((*slot).level).write(Level::Modules);
        core::ptr::addr_of_mut!((*slot).modules)
            .write(LevelList::new(0, ListCursor::STOCK_VISIBLE));
        core::ptr::addr_of_mut!((*slot).actions)
            .write(LevelList::new(0, ListCursor::STOCK_VISIBLE));
        core::ptr::addr_of_mut!((*slot).scopes)
            .write(LevelList::new(SCOPES.len(), ListCursor::STOCK_VISIBLE));
        core::ptr::addr_of_mut!((*slot).anchor).write(None);
        core::ptr::addr_of_mut!((*slot).module_anchor).write(None);
        core::ptr::addr_of_mut!((*slot).mode).write(Mode::Browsing);
        core::ptr::addr_of_mut!((*slot).shown).write(ListCursor::STOCK_VISIBLE);
        (*slot).refresh();
        Ok(())
    }

    /// The chords of the page's lists to `sink`, once its view is open: both levels are lists with the same chords, so a change of level pushes nothing.
    pub fn connect(&mut self, sink: &mut dyn ChordSink) {
        self.modules.connect(sink);
    }

    /// The rows the box of the list holds: the draw reports them on every frame, so the cursor stays in the window it shows and a FUNC move steps by it.
    pub fn set_shown(&mut self, rows: usize) {
        self.shown = rows;
        self.modules.set_shown(rows);
        self.actions.set_shown(rows);
        self.scopes.set_shown(rows);
    }

    /// The source, for a host that plays the other side of it (the chord the user pressed, in a test or a story).
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    fn module_name<'a>(&'a self) -> impl Fn(usize) -> &'a str + 'a {
        move |i| self.source.action(i).module
    }

    /// The actions of module `k`.
    fn span(&self, k: usize) -> Option<Range<usize>> {
        module_span(self.source.len(), self.module_name(), k)
    }

    /// The module under the cursor of the list of modules (`None` on an empty list).
    fn selected_module(&self) -> Option<ModuleKey> {
        let span = self.span(self.modules.selected())?;
        Some(self.source.action(span.start).module_key)
    }

    /// The source's list changed: the cursor of the modules stays on the same module, or on the nearest row when that module is gone. On the second level the cursor stays on the
    /// same action, and when that action is gone the page goes back to the modules.
    fn refresh(&mut self) {
        self.modules
            .set_count(module_count(self.source.len(), self.module_name()));
        let len = self.source.len();
        if let Some(k) = self
            .module_anchor
            .and_then(|m| (0..len).find(|&i| self.source.action(i).module_key == m))
            .and_then(|i| module_of(len, self.module_name(), i))
        {
            self.modules.select(k);
        }
        if self.level == Level::Actions {
            let found = self
                .anchor
                .and_then(|id| (0..len).find(|&i| self.source.action(i).id == id));
            match found.and_then(|i| Some((i, module_of(len, self.module_name(), i)?))) {
                Some((i, k)) => {
                    let span = self.span(k).unwrap_or(i..i + 1);
                    self.modules.select(k);
                    self.actions.set_count(span.len());
                    self.actions.select(i - span.start);
                }
                None => self.level = Level::Modules,
            }
        }
        self.anchor = self.selected_action();
        self.module_anchor = self.selected_module();
        // the question is about an action that is gone: nothing is saved, and the page says so
        if let Mode::Choosing { action, .. } = self.mode {
            if self.action_by_id(action).is_none() {
                self.mode = Mode::NotSaved(SaveRefusal::ModuleGone);
            }
        }
    }

    /// YES on a module: its actions, from the first.
    fn open(&mut self, module: usize) {
        let Some(span) = self.span(module) else {
            return;
        };
        self.modules.select(module);
        self.module_anchor = self.selected_module();
        self.actions = LevelList::new(span.len(), self.shown);
        self.level = Level::Actions;
        self.anchor = self.selected_action();
    }

    /// NO on the actions: the modules, on the one that was open.
    fn close(&mut self) {
        self.level = Level::Modules;
        self.anchor = None;
    }

    /// Takes in the source's changed list and the captured chord. Returns whether the page changed.
    pub fn poll(&mut self) -> bool {
        let moved = self.source.sync();
        if moved {
            self.refresh();
        }
        self.take_chord() || moved
    }

    /// The captured chord, when the source has one: a stock combination asks the source to confirm (the answer comes through [`answer`](Self::answer)), any other goes on to the question
    /// where to save it.
    fn take_chord(&mut self) -> bool {
        let Mode::Capturing(action) = self.mode else {
            return false;
        };
        let chord = match self.source.take_captured() {
            Captured::Pending => return false,
            Captured::Ended => {
                self.mode = Mode::Browsing;
                return true;
            }
            Captured::Chord(chord) => chord,
        };
        if self.source.stock_action(&chord.keys).is_some() {
            self.mode = Mode::Confirming { action, chord };
            if self.source.confirm_stock(&chord.keys).is_err() {
                self.unasked();
            }
        } else {
            self.choose_scope(action, chord);
        }
        true
    }

    /// The answer to the source's confirm: YES goes on to the question where to save, NO drops the captured keys. Returns whether the page changed; an answer with no confirm
    /// pending changes nothing, so a repeat is harmless.
    pub fn answer(&mut self, yes: bool) -> bool {
        let Mode::Confirming { action, chord } = self.mode else {
            return false;
        };
        if yes {
            self.choose_scope(action, chord);
        } else {
            self.mode = Mode::Browsing;
        }
        true
    }

    /// The confirm the source was asked for could not open (another dialog is open): no answer will come. The captured keys are dropped and the page says so. Returns whether the
    /// page changed; with no confirm pending nothing does.
    pub fn unasked(&mut self) -> bool {
        if !matches!(self.mode, Mode::Confirming { .. }) {
            return false;
        }
        self.mode = Mode::NotSaved(SaveRefusal::DialogOpen);
        true
    }

    /// Ask where to save `chord`; with no project service there is one place, and no question.
    fn choose_scope(&mut self, action: ActionId, chord: Chord) {
        if self.source.has_project() {
            self.scopes = LevelList::new(SCOPES.len(), self.shown);
            self.mode = Mode::Choosing { action, chord };
        } else {
            self.save(action, chord, Scope::Device);
        }
    }

    /// The action gets the keys of `chord` in `scope`, and the page goes back to the list on it.
    fn save(&mut self, action: ActionId, chord: Chord, scope: Scope) {
        self.mode = Mode::after(self.source.rebind(action, chord, scope));
        self.refresh();
    }

    /// The action gets its default keys, and the page shows them.
    fn reset(&mut self, action: ActionId) {
        self.mode = Mode::after(self.source.reset(action));
        self.refresh();
    }

    fn end_capture(&mut self) -> PageAction {
        self.source.cancel_capture();
        self.mode = Mode::Browsing;
        PageAction::Changed
    }
}
