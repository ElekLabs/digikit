//! Draws the page's menu spec as native items, keeps them current, and turns a click into the page's event.

use super::spec::{Change, Click, Entry, MenuSpec, Spec, change};
use serde_json::from_str;
use std::{collections::HashMap, sync::Mutex};
use tauri::{
    AppHandle, Emitter, Wry,
    menu::{
        CheckMenuItemBuilder, IsMenuItem, Menu, MenuItemBuilder, MenuItemKind, PredefinedMenuItem,
        Submenu,
    },
};

/// What the page put in each menu last time, by menu title: the entries and the native items drawn for them.
#[derive(Default)]
pub(crate) struct State(Mutex<HashMap<String, Drawn>>);

/// The entries of one menu with the native item drawn for each.
type Drawn = Vec<(Entry, MenuItemKind<Wry>)>;

/// A native item's id is its click: the command id and argument, as JSON.
fn native_id(id: &str, arg: &Option<String>) -> Result<String, String> {
    serde_json::to_string(&Click {
        id: id.to_string(),
        arg: arg.clone(),
    })
    .map_err(|e| e.to_string())
}

fn kind_of(app: &AppHandle, entry: &Entry) -> Result<MenuItemKind<Wry>, String> {
    let made = |e: tauri::Error| e.to_string();
    Ok(match entry {
        Entry::Separator => {
            MenuItemKind::Predefined(PredefinedMenuItem::separator(app).map_err(made)?)
        }
        Entry::Submenu {
            label,
            enabled,
            items,
        } => {
            let submenu = Submenu::new(app, label, *enabled).map_err(made)?;
            for item in items {
                submenu.append(&kind_of(app, item)?).map_err(made)?;
            }
            MenuItemKind::Submenu(submenu)
        }
        Entry::Item {
            id,
            arg,
            label,
            accelerator,
            enabled,
            checked,
        } => {
            let native = native_id(id, arg)?;
            match checked {
                Some(on) => {
                    let builder = CheckMenuItemBuilder::with_id(native, label)
                        .enabled(*enabled)
                        .checked(*on);
                    MenuItemKind::Check(
                        match accelerator {
                            Some(keys) => builder.accelerator(keys),
                            None => builder,
                        }
                        .build(app)
                        .map_err(made)?,
                    )
                }
                None => {
                    let builder = MenuItemBuilder::with_id(native, label).enabled(*enabled);
                    MenuItemKind::MenuItem(
                        match accelerator {
                            Some(keys) => builder.accelerator(keys),
                            None => builder,
                        }
                        .build(app)
                        .map_err(made)?,
                    )
                }
            }
        }
    })
}

/// Set the state of `entry` on the item drawn for it (same structure: `change` said Patch).
fn patch(kind: &MenuItemKind<Wry>, entry: &Entry) -> Result<(), String> {
    let made = |e: tauri::Error| e.to_string();
    match (kind, entry) {
        (MenuItemKind::MenuItem(item), Entry::Item { enabled, .. }) => {
            item.set_enabled(*enabled).map_err(made)
        }
        (
            MenuItemKind::Check(item),
            Entry::Item {
                enabled, checked, ..
            },
        ) => {
            item.set_enabled(*enabled).map_err(made)?;
            item.set_checked(checked.unwrap_or(false)).map_err(made)
        }
        (MenuItemKind::Submenu(submenu), Entry::Submenu { enabled, items, .. }) => {
            submenu.set_enabled(*enabled).map_err(made)?;
            let drawn = submenu.items().map_err(made)?;
            for (kind, entry) in drawn.iter().zip(items) {
                patch(kind, entry)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn submenu_titled(menu: &Menu<Wry>, title: &str) -> tauri::Result<Option<Submenu<Wry>>> {
    Ok(menu.items()?.into_iter().find_map(|item| {
        item.as_submenu()
            .filter(|m| m.text().is_ok_and(|t| t == title))
            .cloned()
    }))
}

/// The standard macOS menus (app, Edit, Window, and File and View with their own items); the page's items come on top.
pub(crate) fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    Menu::default(app)
}

/// Bring the page's items at the top of each menu of `spec` up to date: an entry whose structure is unchanged only has its state set,
/// the others are drawn again; a menu whose entries changed in number is drawn again whole.
pub(crate) fn set(app: &AppHandle, state: &State, spec: Spec) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let made = |e: tauri::Error| e.to_string();
    let mut installed = state.0.lock().map_err(|e| e.to_string())?;
    for MenuSpec { title, items } in spec.menus {
        let submenu = match submenu_titled(&menu, &title).map_err(made)? {
            Some(submenu) => submenu,
            None => {
                let submenu = Submenu::new(app, &title, true).map_err(made)?;
                menu.append(&submenu).map_err(made)?;
                submenu
            }
        };
        let mut drawn = installed.remove(&title).unwrap_or_default();
        if drawn.len() != items.len() {
            for (_, old) in drawn.drain(..) {
                submenu.remove(&old).map_err(made)?;
            }
        }
        let mut next = Vec::with_capacity(items.len());
        let mut old = drawn.into_iter();
        for (at, entry) in items.into_iter().enumerate() {
            let kept = match old.next() {
                Some((was, kind)) => match change(&was, &entry) {
                    Change::None => Some(kind),
                    Change::Patch => {
                        patch(&kind, &entry)?;
                        Some(kind)
                    }
                    Change::Rebuild => {
                        submenu.remove(&kind).map_err(made)?;
                        None
                    }
                },
                None => None,
            };
            let kind = match kept {
                Some(kind) => kind,
                None => {
                    let kind = kind_of(app, &entry)?;
                    submenu
                        .insert(&kind as &dyn IsMenuItem<Wry>, at)
                        .map_err(made)?;
                    kind
                }
            };
            next.push((entry, kind));
        }
        installed.insert(title, next);
    }
    Ok(())
}

pub(crate) fn dispatch(app: &AppHandle, event: tauri::menu::MenuEvent) {
    // an item of the standard menus has a plain id, not a click: it is the system's
    if let Ok(click) = from_str::<Click>(event.id().as_ref()) {
        let _ = app.emit_to("main", "workbench-menu-command", click);
    }
}
