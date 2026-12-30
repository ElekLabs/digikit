//! The page's menu spec and what a change of it needs: the new state set on the items drawn, or the items drawn again. Pure, so it
//! is built (and tested) on every platform; only macOS draws it.

use serde::{Deserialize, Serialize};

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum Entry {
    Item {
        id: String,
        arg: Option<String>,
        label: String,
        accelerator: Option<String>,
        enabled: bool,
        checked: Option<bool>,
    },
    Separator,
    Submenu {
        label: String,
        enabled: bool,
        items: Vec<Entry>,
    },
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
#[derive(Deserialize)]
pub(super) struct MenuSpec {
    pub(super) title: String,
    pub(super) items: Vec<Entry>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
#[derive(Deserialize)]
pub(crate) struct Spec {
    pub(super) menus: Vec<MenuSpec>,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
/// What a click sends back to the page, and what a native item's id holds (as JSON).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub(super) struct Click {
    pub(super) id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) arg: Option<String>,
}

/// The native id of the host's own Quit item. Not a page command: every page item's id is a `Click` in JSON.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
pub(super) const HOST_QUIT: &str = "host-quit";

/// Whose item was chosen.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
#[derive(Debug, PartialEq)]
pub(super) enum Chosen {
    Quit,
    Page(Click),
}

/// What the native item `id` stands for; none for an item of the standard menus, which is the system's.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
pub(super) fn chosen(id: &str) -> Option<Chosen> {
    if id == HOST_QUIT {
        return Some(Chosen::Quit);
    }
    serde_json::from_str(id).ok().map(Chosen::Page)
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
/// What the entry already drawn needs to become `new`.
#[derive(Debug, PartialEq)]
pub(super) enum Change {
    /// Nothing differs.
    None,
    /// Only enabled or checked differ: set them on the items drawn.
    Patch,
    /// The structure differs (ids, labels, accelerators, the items of a submenu): draw it again.
    Rebuild,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
pub(super) fn change(old: &Entry, new: &Entry) -> Change {
    if old == new {
        return Change::None;
    }
    if same_structure(old, new) {
        Change::Patch
    } else {
        Change::Rebuild
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // only the macOS renderer builds from it
fn same_structure(old: &Entry, new: &Entry) -> bool {
    match (old, new) {
        (Entry::Separator, Entry::Separator) => true,
        (
            Entry::Item {
                id,
                arg,
                label,
                accelerator,
                checked,
                ..
            },
            Entry::Item {
                id: new_id,
                arg: new_arg,
                label: new_label,
                accelerator: new_accelerator,
                checked: new_checked,
                ..
            },
        ) => {
            id == new_id
                && arg == new_arg
                && label == new_label
                && accelerator == new_accelerator
                && checked.is_some() == new_checked.is_some()
        }
        (
            Entry::Submenu { label, items, .. },
            Entry::Submenu {
                label: new_label,
                items: new_items,
                ..
            },
        ) => {
            label == new_label
                && items.len() == new_items.len()
                && items
                    .iter()
                    .zip(new_items)
                    .all(|(a, b)| same_structure(a, b))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
