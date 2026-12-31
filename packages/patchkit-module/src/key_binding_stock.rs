//! `KeyBindingStock`: the pack-time check of a module's default key bindings against the stock key combinations of each device it targets (docs/plans/shortcuts.md 8.8). A binding
//! that takes a stock combination is a warning, never an error; a key group that a targeted device lacks is an error, as `patchkit gen` makes it for a group in a press.
//!
//! The check reads the bindings from the packed file through its EXPORTS items (the four `dk_module_*` table symbols) and its image, with `ModuleShortcuts::extract`, the reader the pack uses. The stock data is host data and is not
//! on the card (the service does not check at load).

use crate::dkm::Dkm;
use crate::error::*;
use crate::module_shortcuts::{ModuleShortcuts, TableSizes};
use crate::sdkgen::{KEY_GROUP_BASE, key_group_order};
use crate::stock_keys::{Severity, StockKeys};
use dkheader::PackageHeader;
use dkrt_sdk::key_pair::KeyPair;
use dkrt_sdk::key_range::KeyRange;

/// One default binding as the check sees it: the text the warning names it by, and its keys.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BindingKeys {
    name: String,
    hold: u16,
    press: u16,
    /// The `count` of the action the binding names: above 1, the action has that many numbers.
    numbers: u32,
}

impl BindingKeys {
    pub fn new(name: &str, hold: u16, press: u16) -> BindingKeys {
        BindingKeys {
            name: name.into(),
            hold,
            press,
            numbers: 0,
        }
    }

    /// The same binding of an action with `count` numbers.
    pub fn numbered(self, count: u32) -> BindingKeys {
        BindingKeys {
            numbers: count,
            ..self
        }
    }

    /// The bindings of the packed file `file` (a `.dkm`), each named by the label of its action: what the loader and the manager read from the header.
    pub fn of_file(file: &[u8]) -> Result<Vec<BindingKeys>> {
        BindingKeys::of_dkm(&Dkm::parse(file)?)
    }

    /// The bindings of a parsed file, named as [`BindingKeys::of_file`] names them.
    pub fn of_dkm(dkm: &Dkm) -> Result<Vec<BindingKeys>> {
        let header =
            PackageHeader::parse(&dkm.register).map_err(|e| err!("header table: {e:?}"))?;
        let exports: Vec<_> = header.exports().collect();
        let symbol = |name: &str| {
            let hash = dkheader::name_hash(name);
            Ok(exports.iter().find(|p| p.a == hash).map(|p| p.b))
        };
        let shortcuts =
            ModuleShortcuts::extract(&dkm.image, &dkm.reloc_words(), &symbol, TableSizes::Packed)?;
        Ok(shortcuts
            .bindings()
            .iter()
            .filter_map(|b| {
                let (hold, press) = b.keys()?;
                let action = shortcuts.actions().iter().find(|a| a.id() == b.target());
                let label = action.map_or_else(|| b.target(), |a| a.label());
                let count = action.map_or(0, |a| a.count());
                Some(BindingKeys::new(label, hold, press).numbered(count))
            })
            .collect())
    }

    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn hold(&self) -> u16 {
        self.hold
    }
    pub fn press(&self) -> u16 {
        self.press
    }
}

pub struct KeyBindingStock<'a> {
    stock: &'a StockKeys,
}

impl<'a> KeyBindingStock<'a> {
    pub fn new(stock: &'a StockKeys) -> KeyBindingStock<'a> {
        KeyBindingStock { stock }
    }

    /// The keys of a binding on `device`: the hold key and the press range (one key, or the keys of the group on that device).
    pub fn keys_on(&self, device: &str, b: &BindingKeys) -> Result<KeyPair> {
        let who = format!("key binding {:?}", b.name());
        let hold = u8::try_from(b.hold())
            .map_err(|_| err!("{who}: hold {} is no logical key", b.hold()))?;
        let press = u32::from(b.press());
        let range = if press > KEY_GROUP_BASE {
            let name = key_group_order()
                .get((press - KEY_GROUP_BASE - 1) as usize)
                .cloned()
                .ok_or_else(|| err!("{who}: press {press} is no key group"))?;
            self.stock
                .group_range(device, &name)
                .map_err(|e| err!("{who}: {e}"))?
                .ok_or_else(|| {
                    err!("{who}: press group {name}: {device}'s keys file has no such group")
                })?
        } else {
            KeyRange::new(press as u8, 1)
        };
        let keys = KeyPair::new(hold, range);
        if keys.press().contains(u32::from(hold)).is_some() {
            return Err(err!(
                "{who}: on {device} the hold key is inside the press range"
            ));
        }
        Ok(keys)
    }

    /// What no device can bind, on each of `devices` (short names): a key group the device lacks or whose keys are not consecutive, a hold key inside the press range (`keys_on`), a key
    /// group with more keys than a numbered action has numbers, and two
    /// bindings of one module that take the same keys (`KeyPair::clashes`, the rule the service applies between modules). The packer runs it on every path that packs.
    pub fn check(&self, devices: &[String], bindings: &[BindingKeys]) -> Result<()> {
        for device in devices {
            let mut taken: Vec<(&BindingKeys, KeyPair)> = vec![];
            for b in bindings {
                let keys = self.keys_on(device, b)?;
                let size = u32::from(keys.press().count());
                if b.numbers > 1 && size > b.numbers {
                    return Err(err!(
                        "key binding {:?}: {size} keys on {device} for {} numbers: make `count` of the action at least {size}",
                        b.name(),
                        b.numbers
                    ));
                }
                if let Some((other, _)) = taken.iter().find(|(_, k)| k.clashes(&keys)) {
                    return Err(err!(
                        "key bindings {:?} and {:?} take overlapping keys under one hold key on {device}",
                        other.name(),
                        b.name()
                    ));
                }
                taken.push((b, keys));
            }
        }
        Ok(())
    }

    /// One warning for each stock combination that a binding takes, on each of `devices` (short names). A global combination is a hard clash, a page or mode one a soft clash.
    pub fn warnings(
        &self,
        module: &str,
        devices: &[String],
        bindings: &[BindingKeys],
    ) -> Result<Vec<String>> {
        let mut out = vec![];
        for b in bindings {
            for device in devices {
                for c in self.stock.clashes(device, &self.keys_on(device, b)?) {
                    let how = match c.severity {
                        Severity::Hard => "takes a global stock combination",
                        Severity::Soft => "takes a stock combination of a view",
                    };
                    out.push(format!(
                        "{module}: key binding {:?} {how} on {}: {:?} ({})",
                        b.name(),
                        c.device,
                        c.stock_action,
                        c.context
                    ));
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests;
