//! The key default: what a full-screen view does with a new press that its module does not use.

use crate::logical_key::LogicalKey;
use dkrt_sdk::keys;

/// What the pool does with a new press of a full-screen view that the module did not use (it returned 0, or the view has no key callback).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum KeyDefault {
    /// The view takes the press and claims it for nobody: nothing below sees it, and its repeats and release are consumed with no call, for the module or the firmware.
    Stop,
    /// The view is asked to close at once and the key is taken and claimed for nobody, as `Stop`: the stock screen below, where the key would close a menu as well, gets neither press, repeats nor release.
    CloseStop,
    /// The view is asked to close at once and the press goes on, unclaimed: the stock screen gets the press and the release.
    ClosePass,
    /// The press goes on to the views below, unclaimed.
    Pass,
}

/// The one place that decides the default, by logical key (`None`: a panel code with no name). A later override of a view replaces this function's answer here and nowhere else.
pub(crate) fn key_default(key: Option<LogicalKey>) -> KeyDefault {
    let Some(key) = key else {
        return KeyDefault::Pass;
    };
    // NO leaves the page, and the stock menu below would close too. Asked first: the arms below take the range YES to RIGHT, which holds NO, and a match with a hole in
    // that range becomes a jump table, which the ColdFire object must not hold (the ISA check of `patchkit build`)
    if key.raw() == keys::NO {
        return KeyDefault::CloseStop;
    }
    match key.raw() {
        // the stock menus consume these, and a trig the page does not use must not change a hidden step or sound
        keys::TRIG1..=keys::TRIG16
        | keys::YES..=keys::RIGHT
        | keys::ENC1..=keys::ENC8
        | keys::LEVEL_PUSH => KeyDefault::Stop,
        // the keys of the `page` group (devices/*-keys.toml) change the stock page and close the stock menus; SETTINGS does the same to an open SETTINGS menu
        keys::PAGE_TRIG
        | keys::SRC
        | keys::FLTR
        | keys::AMP
        | keys::FX
        | keys::MOD
        | keys::SETTINGS => KeyDefault::ClosePass,
        _ => KeyDefault::Pass,
    }
}
