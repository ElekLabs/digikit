//! Turns the page's menu spec into native items and back: the clicks.

use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Mutex};
use tauri::{
    AppHandle, Emitter, Wry,
    menu::{
        CheckMenuItemBuilder, IsMenuItem, Menu, MenuItemBuilder, MenuItemKind, PredefinedMenuItem,
        Submenu,
    },
};

/// Separates the command id from its argument in a native item's id: a click carries both.
const ARG: char = '\u{1f}';

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Entry {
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

#[derive(Deserialize)]
struct MenuSpec {
    title: String,
    items: Vec<Entry>,
}

#[derive(Deserialize)]
pub(crate) struct Spec {
    menus: Vec<MenuSpec>,
}

/// What a click sends back to the page.
#[derive(Serialize, Clone)]
struct Click {
    id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    arg: Option<String>,
}

/// The items the page put in each menu last time, by menu title: replaced by the next spec.
#[derive(Default)]
pub(crate) struct State(Mutex<HashMap<String, Vec<MenuItemKind<Wry>>>>);

fn click_of(native_id: &str) -> Click {
    match native_id.split_once(ARG) {
        Some((id, arg)) => Click {
            id: id.to_string(),
            arg: Some(arg.to_string()),
        },
        None => Click {
            id: native_id.to_string(),
            arg: None,
        },
    }
}

fn native_id(id: &str, arg: &Option<String>) -> String {
    match arg {
        Some(arg) => format!("{id}{ARG}{arg}"),
        None => id.to_string(),
    }
}

fn kind_of(app: &AppHandle, entry: &Entry) -> tauri::Result<MenuItemKind<Wry>> {
    Ok(match entry {
        Entry::Separator => MenuItemKind::Predefined(PredefinedMenuItem::separator(app)?),
        Entry::Submenu {
            label,
            enabled,
            items,
        } => {
            let submenu = Submenu::new(app, label, *enabled)?;
            for item in items {
                submenu.append(&kind_of(app, item)?)?;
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
            let native = native_id(id, arg);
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
                        .build(app)?,
                    )
                }
                None => {
                    let builder = MenuItemBuilder::with_id(native, label).enabled(*enabled);
                    MenuItemKind::MenuItem(
                        match accelerator {
                            Some(keys) => builder.accelerator(keys),
                            None => builder,
                        }
                        .build(app)?,
                    )
                }
            }
        }
    })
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

/// Replace the page's items at the top of each menu of `spec`.
pub(crate) fn set(app: &AppHandle, state: &State, spec: Spec) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let mut installed = state.0.lock().map_err(|e| e.to_string())?;
    for MenuSpec { title, items } in spec.menus {
        let submenu = match submenu_titled(&menu, &title).map_err(|e| e.to_string())? {
            Some(submenu) => submenu,
            None => {
                let submenu = Submenu::new(app, &title, true).map_err(|e| e.to_string())?;
                menu.append(&submenu).map_err(|e| e.to_string())?;
                submenu
            }
        };
        for old in installed.remove(&title).unwrap_or_default() {
            submenu.remove(&old).map_err(|e| e.to_string())?;
        }
        let kinds = items
            .iter()
            .map(|entry| kind_of(app, entry))
            .collect::<tauri::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?;
        for (at, kind) in kinds.iter().enumerate() {
            submenu
                .insert(kind as &dyn IsMenuItem<Wry>, at)
                .map_err(|e| e.to_string())?;
        }
        installed.insert(title, kinds);
    }
    Ok(())
}

pub(crate) fn dispatch(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let _ = app.emit_to(
        "main",
        "workbench-menu-command",
        click_of(event.id().as_ref()),
    );
}
