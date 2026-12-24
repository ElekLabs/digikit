//! What a service shows from outside, compared before and after a step.
use super::*;

/// What a service shows from outside: the firmware words it wrote, the DSP state and the words on the link, its settings, its capacity counts and its own view.
#[derive(Clone, PartialEq)]
pub struct Snapshot {
    pub(super) mem: BTreeMap<u32, u32>,
    pub(super) dsp: Vec<u8>,
    /// The bytes of the service's own row tables (`Fixture::rows`).
    pub(super) rows: Vec<u8>,
    /// The last word written to each (window, word) of the link, where it is not 0 (a word that was never written is 0 in the DSP as well).
    pub(super) link: BTreeMap<(u32, u32), u32>,
    /// The live values the link queue holds (window, word, value, not yet taken) and the requests queued or in flight.
    pub(super) live: Vec<(u32, u32, u32, bool)>,
    pub(super) reqs: usize,
    /// The last word on the link at each of `Fixture::enable` (0: none).
    pub(super) enable: Vec<u32>,
    pub(super) settings: Vec<(Vec<u8>, Vec<u8>)>,
    /// The capacity the platform tables report (the pools the ledger takes from them): per table its name, capacity and the rows in use (leased).
    pub(super) pools: Vec<(u32, u16, u16)>,
    pub(super) state: Vec<u32>,
    /// What the service keeps on purpose after a module's unload (`Fixture::survives`); never part of a comparison between two snapshots (its `PartialEq` is always true).
    pub(super) survives: Survivors,
}

/// The view of the data that outlives an unload on purpose. It is shown by `differing_areas` (as its own area, `survives`) and by `leaves_no_residue` 's check that `a2` differs from `A`,
/// and ignored by every equality, so that "the state is back at its start" holds without it.
#[derive(Clone, Debug, Default)]
pub(super) struct Survivors(pub(super) Vec<u32>);

impl PartialEq for Survivors {
    fn eq(&self, _: &Survivors) -> bool {
        true
    }
}

impl Snapshot {
    /// The snapshot with each MISSING placeholder row of the service's row tables as a free row (`Rows::without_placeholders`).
    pub fn without_placeholders(&self, rows: &Rows) -> Snapshot {
        let mut out = self.clone();
        out.rows = (rows.without_placeholders)(&self.rows);
        out
    }

    /// This snapshot with the memory words that `start` holds the same left out: what was written since `start`, for a service whose free rows are not zero (the image's gap rows)
    /// and so are in the start state.
    pub fn without_start(&self, start: &Snapshot) -> Snapshot {
        let mut out = self.clone();
        out.mem.retain(|k, v| start.mem.get(k) != Some(v));
        out
    }

    /// This snapshot with each memory word that differs from `start` and that `kept` names, and each byte of the service's row tables that `kept_rows` names (a value the service leaves
    /// in a free row on purpose), put back to `start`'s: what a step changed, but for the values the fixture says are free values of the service.
    pub fn without_kept(
        &self,
        start: &Snapshot,
        kept: &dyn Fn(u32, u32) -> bool,
        kept_rows: &dyn Fn(usize, u8) -> bool,
    ) -> Snapshot {
        let mut out = self.clone();
        for (k, v) in &self.mem {
            let s = start.mem.get(k).copied().unwrap_or(0);
            if *v != s && kept(*k, *v) {
                out.mem.insert(*k, s);
            }
        }
        out.mem.retain(|_, v| *v != 0);
        for (i, b) in self.rows.iter().enumerate() {
            if start.rows.get(i).is_some_and(|s| s != b) && kept_rows(i, *b) {
                out.rows[i] = start.rows[i];
            }
        }
        out
    }

    /// `without_placeholders`, and the rows in the order of their types (`Rows::by_type`).
    pub fn by_type(&self, rows: &Rows) -> Snapshot {
        let mut out = self.without_placeholders(rows);
        out.rows = (rows.by_type)(&out.rows);
        out
    }

    /// Rows that are MISSING placeholders in this snapshot.
    pub fn placeholder_rows(&self, rows: &Rows) -> usize {
        (rows.placeholder_rows)(&self.rows)
    }

    pub fn small(&self) -> (Vec<(u32, u16, u16)>, Vec<u32>) {
        (self.pools.clone(), self.state.clone())
    }

    /// What `self` wrote and `other` does not hold any more: every word, link word and DSP state byte that is not 0 in `self` and has another value in `other`.
    /// `other` may have more (rows a module cleared hold the service's free values, rows that were never used hold 0). A memory word that `kept` names (a value the service leaves
    /// on purpose) may differ. Each area lists its first 8.
    pub fn lost_in(
        &self,
        other: &Snapshot,
        kept: &dyn Fn(u32, u32) -> bool,
        kept_dsp: &dyn Fn(usize, u8) -> bool,
        kept_rows: &dyn Fn(usize, u8) -> bool,
    ) -> String {
        let mut out = String::new();
        let mut n = 0;
        for (k, v) in &self.mem {
            let o = other.mem.get(k).copied().unwrap_or(0);
            if o != *v && !kept(*k, o) && n < 8 {
                out.push_str(&std::format!("  mem {k:x}: {v:#x} -> {o:#x}\n"));
                n += 1;
            }
        }
        let mut n = 0;
        for (k, v) in &self.link {
            let o = other.link.get(k).copied().unwrap_or(0);
            if *v != 0 && o != *v && n < 8 {
                out.push_str(&std::format!("  link {k:x?}: {v:#x} -> {o:#x}\n"));
                n += 1;
            }
        }
        let mut n = 0;
        for (i, b) in self.dsp.iter().enumerate() {
            if *b != 0 && other.dsp[i] != *b && !kept_dsp(i, other.dsp[i]) && n < 8 {
                out.push_str(&std::format!(
                    "  dsp state byte {i}: {b:#x} -> {:#x}\n",
                    other.dsp[i]
                ));
                n += 1;
            }
        }
        let mut n = 0;
        for (i, b) in self.rows.iter().enumerate() {
            if *b != 0 && other.rows[i] != *b && !kept_rows(i, other.rows[i]) && n < 8 {
                out.push_str(&std::format!(
                    "  row table byte {i}: {b:#x} -> {:#x}\n",
                    other.rows[i]
                ));
                n += 1;
            }
        }
        if self.settings != other.settings {
            out.push_str("  settings differ\n");
        }
        if self.state != other.state {
            out.push_str(&std::format!(
                "  state {:x?} -> {:x?}\n",
                self.state,
                other.state
            ));
        }
        out
    }

    /// What an unload leaves of the start state. `self` is the state with the module loaded, `start` the state before the load, `end` the state after the unload.
    /// Two rules, each over memory words, DSP state bytes and settings; the exceptions are `kept` (memory addresses) and `kept_dsp` (DSP state byte offsets), never
    /// the words the unload wrote:
    /// - a word that the load changed and that holds the loaded value after the unload is a leftover (this includes an unload that writes the module's own value back);
    /// - a word that differs from `start` after the unload is a leftover (a constant such as an active flag, or another value).
    ///
    /// Settings are compared whole. Lists the first 8 of each area.
    pub fn survivors(
        &self,
        start: &Snapshot,
        end: &Snapshot,
        kept: &dyn Fn(u32, u32) -> bool,
        kept_dsp: &dyn Fn(usize, u8) -> bool,
        kept_rows: &dyn Fn(usize, u8) -> bool,
    ) -> String {
        let mut out = String::new();
        let mut n = 0;
        let keys: BTreeSet<u32> = self
            .mem
            .keys()
            .chain(start.mem.keys())
            .chain(end.mem.keys())
            .copied()
            .collect();
        for k in keys {
            let get = |s: &Snapshot| s.mem.get(&k).copied().unwrap_or(0);
            let (l, s, e) = (get(self), get(start), get(end));
            if e != s && !kept(k, e) && n < 8 {
                let why = if e == l {
                    "the load wrote it, the unload left it"
                } else {
                    "not the start value"
                };
                out.push_str(&std::format!(
                    "  mem {k:x}: start {s:#x}, loaded {l:#x}, after the unload {e:#x} ({why})\n"
                ));
                n += 1;
            }
        }
        let mut n = 0;
        for i in 0..end.dsp.len() {
            if end.dsp[i] != start.dsp[i] && !kept_dsp(i, end.dsp[i]) && n < 8 {
                out.push_str(&std::format!(
                    "  dsp state byte {i}: start {:#x}, loaded {:#x}, after the unload {:#x}\n",
                    start.dsp[i],
                    self.dsp[i],
                    end.dsp[i]
                ));
                n += 1;
            }
        }
        let mut n = 0;
        for i in 0..end.rows.len() {
            if end.rows[i] != start.rows[i] && !kept_rows(i, end.rows[i]) && n < 8 {
                out.push_str(&std::format!(
                    "  row table byte {i}: start {:#x}, loaded {:#x}, after the unload {:#x}\n",
                    start.rows[i],
                    self.rows[i],
                    end.rows[i]
                ));
                n += 1;
            }
        }
        if end.settings != start.settings {
            out.push_str("  settings after the unload differ from the start\n");
        }
        out
    }

    /// The memory words in which two snapshots differ, one line each (`address: this / other`, a missing word as `-`): at most 16 lines.
    pub fn mem_diff(&self, other: &Snapshot) -> String {
        let keys: std::collections::BTreeSet<u32> =
            self.mem.keys().chain(other.mem.keys()).copied().collect();
        let word = |m: &BTreeMap<u32, u32>, k: u32| {
            m.get(&k).map_or("-".to_string(), |v| format!("{v:#010x}"))
        };
        keys.into_iter()
            .filter(|k| self.mem.get(k) != other.mem.get(k))
            .take(16)
            .map(|k| {
                format!(
                    "  {k:#010x}: {} / {}\n",
                    word(&self.mem, k),
                    word(&other.mem, k)
                )
            })
            .collect()
    }

    /// The areas in which two snapshots differ: memory, DSP state, settings, the service's state, and what survives an unload on purpose.
    pub fn differing_areas(&self, other: &Snapshot) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.mem != other.mem {
            v.push("memory");
        }
        if self.dsp != other.dsp || self.rows != other.rows {
            v.push("dsp");
        }
        if self.settings != other.settings {
            v.push("settings");
        }
        if self.state != other.state {
            v.push("state");
        }
        if self.survives.0 != other.survives.0 {
            v.push("survives");
        }
        v
    }

    /// The state after a module's unload as another module with the same keys leaves it: memory words, DSP state bytes, the queue of the link and the words that turn
    /// the rows off, settings, capacity counts and the service's view. The last words sent for a row's content are not compared (they differ with the module).
    pub fn same_after_unload(&self, other: &Snapshot, with_enable: bool) -> Result<(), String> {
        let (mut a, mut b) = (self.clone(), other.clone());
        a.link.clear();
        b.link.clear();
        if !with_enable {
            a.enable.clear();
            b.enable.clear();
        }
        if a == b {
            Ok(())
        } else {
            Err(a.diff(&b))
        }
    }

    /// The first differences between two snapshots, for the failure message.
    pub fn diff(&self, other: &Snapshot) -> String {
        let mut out = String::new();
        fn map<K: Ord + Copy + core::fmt::Debug>(
            out: &mut String,
            what: &str,
            a: &BTreeMap<K, u32>,
            b: &BTreeMap<K, u32>,
        ) {
            let mut n = 0;
            for k in a.keys().chain(b.keys()) {
                let (x, y) = (
                    a.get(k).copied().unwrap_or(0),
                    b.get(k).copied().unwrap_or(0),
                );
                if x != y && n < 8 {
                    out.push_str(&std::format!("  {what} {k:x?}: {x:#x} -> {y:#x}\n"));
                    n += 1;
                }
            }
        }
        map(&mut out, "mem", &self.mem, &other.mem);
        map(&mut out, "link", &self.link, &other.link);
        if self.enable != other.enable {
            out.push_str(&std::format!(
                "  row enable words on the link {:x?} -> {:x?}\n",
                self.enable,
                other.enable
            ));
        }
        if self.live != other.live || self.reqs != other.reqs {
            out.push_str(&std::format!(
                "  link queue: live {:x?}, {} requests -> live {:x?}, {} requests\n",
                self.live,
                self.reqs,
                other.live,
                other.reqs
            ));
        }
        if self.dsp != other.dsp {
            let at = (0..self.dsp.len())
                .find(|i| self.dsp[*i] != other.dsp[*i])
                .unwrap_or(0);
            out.push_str(&std::format!("  dsp state differs from byte {at}\n"));
        }
        if self.rows != other.rows {
            let at = (0..self.rows.len())
                .find(|i| self.rows[*i] != other.rows[*i])
                .unwrap_or(0);
            out.push_str(&std::format!("  row tables differ from byte {at}\n"));
        }
        if self.settings != other.settings {
            out.push_str(&std::format!(
                "  settings: {} -> {} entries\n",
                self.settings.len(),
                other.settings.len()
            ));
        }
        if self.pools != other.pools {
            out.push_str(&std::format!(
                "  pools {:?} -> {:?}\n",
                self.pools,
                other.pools
            ));
        }
        if self.state != other.state {
            out.push_str(&std::format!(
                "  state {:x?} -> {:x?}\n",
                self.state,
                other.state
            ));
        }
        out
    }
}
