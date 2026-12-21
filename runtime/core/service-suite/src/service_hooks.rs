//! The hooks of a service as its fixture says them: which entries to fire, and which do not run on the host. The suite counts the calls; a fixture keeps no counter of its own.
use std::cell::Cell;
use std::vec::Vec;

/// A hook that runs on the host: its name, its entry, and how often the suite called it.
type Fired = (&'static str, fn(), Cell<u32>);

/// What the fixture says of the `[[hook]]`s of `dks/module.toml`. Each hook is named once: fired (`fire`) or judged elsewhere (`elsewhere`).
#[derive(Default)]
pub struct Hooks {
    fired: Vec<Fired>,
    elsewhere: Vec<(&'static str, &'static str)>,
}

impl Hooks {
    /// A hook whose entry runs on the host: `entry` calls it once with arguments that make it do its work. The suite counts the calls.
    pub fn fire(&mut self, name: &'static str, entry: fn()) -> &mut Self {
        self.not_known(name);
        self.fired.push((name, entry, Cell::new(0)));
        self
    }

    /// Hooks whose entry the host cannot run (assembler that only writes a word for the tick to take), with the one reason and the tests that cover them.
    pub fn elsewhere(&mut self, names: &[&'static str], why: &'static str) -> &mut Self {
        for &name in names {
            self.not_known(name);
            self.elsewhere.push((name, why));
        }
        self
    }

    fn not_known(&self, name: &str) {
        assert!(
            !self.fired.iter().any(|(n, ..)| *n == name)
                && !self.elsewhere.iter().any(|(n, _)| *n == name),
            "the hook `{name}` is said twice in the fixture's `hooks`"
        );
    }

    /// Fire the hook `name` once; `false` when the fixture does not fire it.
    pub(crate) fn run(&self, name: &str) -> bool {
        let Some((_, entry, calls)) = self.fired.iter().find(|(n, ..)| *n == name) else {
            return false;
        };
        calls.set(calls.get() + 1);
        entry();
        true
    }

    /// How often the entry of the hook `name` was fired.
    pub(crate) fn calls(&self, name: &str) -> u32 {
        self.fired
            .iter()
            .find(|(n, ..)| *n == name)
            .map_or(0, |(_, _, c)| c.get())
    }

    /// The hooks judged elsewhere, each with its reason.
    pub(crate) fn judged_elsewhere(&self) -> &[(&'static str, &'static str)] {
        &self.elsewhere
    }

    /// The names of the hooks the fixture fires.
    pub(crate) fn fired(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.fired.iter().map(|(n, ..)| *n)
    }

    /// The reason the hook `name` is judged elsewhere, if it is.
    pub(crate) fn why_elsewhere(&self, name: &str) -> Option<&'static str> {
        self.elsewhere
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, w)| *w)
    }

    /// Whether the fixture fires the hook `name`.
    pub(crate) fn fires(&self, name: &str) -> bool {
        self.fired.iter().any(|(n, ..)| *n == name)
    }
}
