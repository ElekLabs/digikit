use tauri::AppHandle;
#[cfg(target_os = "macos")]
use tauri::{
    Emitter,
    menu::{CheckMenuItemBuilder, Menu, MenuItemBuilder, PredefinedMenuItem, Submenu},
};

/// The ids, labels and accelerators of the workspace commands: the same list as
/// `ui/src/workspace-commands.ts`, which the in-app Workspace menu uses. Change both together.
/// Close Workspace has no accelerator: CmdOrCtrl+W stays Close Window. Open Recent is in the
/// in-app menu only: a native submenu would be rebuilt on every change of the list.
#[cfg(target_os = "macos")]
const ACTIONS: &[(&str, &str, Option<&str>)] = &[
    ("new", "New Workspace…", Some("CmdOrCtrl+N")),
    ("open", "Open…", Some("CmdOrCtrl+O")),
    ("save", "Save", Some("CmdOrCtrl+S")),
    ("save-as", "Save As…", Some("CmdOrCtrl+Shift+S")),
    ("rename", "Rename…", None),
    ("close", "Close Workspace", None),
];

/// The View commands: the same list as `ui/src/view-commands.ts` (ids and labels). Change both together. They are always enabled: the
/// page applies them to the layout it has.
#[cfg(target_os = "macos")]
const VIEW_ACTIONS: &[(&str, &str)] = &[
    ("use-layout-default", "Use Layout as Default"),
    ("reset-layout", "Reset Layout"),
];

/// The pane toggles: the same ids, labels and accelerators as `paneCommands` in `ui/src/view-commands.ts`. Change both together. On
/// macOS the menu owns these keys (the page does not handle them); the page tells the check state with `workspace_set_view_checks`.
#[cfg(target_os = "macos")]
const PANE_ACTIONS: &[(&str, &str, &str)] = &[
    ("sidebar", "Sidebar", "CmdOrCtrl+0"),
    ("instruments", "Instruments", "CmdOrCtrl+J"),
    ("inspector", "Inspector", "CmdOrCtrl+Alt+0"),
];

#[cfg(target_os = "macos")]
fn view_menu(menu: &Menu<tauri::Wry>) -> tauri::Result<Option<Submenu<tauri::Wry>>> {
    Ok(menu.items()?.into_iter().find_map(|item| {
        item.as_submenu()
            .filter(|m| m.text().is_ok_and(|t| t == "View"))
            .cloned()
    }))
}

#[cfg(target_os = "macos")]
fn file_menu(menu: &Menu<tauri::Wry>) -> tauri::Result<Option<Submenu<tauri::Wry>>> {
    Ok(menu.items()?.into_iter().find_map(|item| {
        item.as_submenu()
            .filter(|m| m.text().is_ok_and(|t| t == "File"))
            .cloned()
    }))
}

#[cfg(target_os = "macos")]
pub(crate) fn build(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::default(app)?;
    let items = ACTIONS
        .iter()
        .map(|(id, title, keys)| {
            let builder =
                MenuItemBuilder::with_id(format!("workspace-{id}"), *title).enabled(false);
            match keys {
                Some(keys) => builder.accelerator(*keys),
                None => builder,
            }
            .build(app)
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    if let Some(file) = file_menu(&menu)? {
        for (i, item) in items.iter().enumerate() {
            file.insert(item, i)?;
        }
        file.insert(&PredefinedMenuItem::separator(app)?, items.len())?;
    } else {
        let file = Submenu::new(app, "File", true)?;
        for item in &items {
            file.append(item)?;
        }
        menu.insert(&file, usize::from(cfg!(target_os = "macos")))?;
    }
    let pane_items = PANE_ACTIONS
        .iter()
        .map(|(id, title, keys)| {
            CheckMenuItemBuilder::with_id(format!("view-{id}"), *title)
                .accelerator(*keys)
                .checked(true)
                .build(app)
        })
        .collect::<tauri::Result<Vec<_>>>()?;
    let view_items = VIEW_ACTIONS
        .iter()
        .map(|(id, title)| MenuItemBuilder::with_id(format!("view-{id}"), *title).build(app))
        .collect::<tauri::Result<Vec<_>>>()?;
    let view = match view_menu(&menu)? {
        Some(view) => view,
        None => {
            let view = Submenu::new(app, "View", true)?;
            menu.insert(&view, 3)?;
            view
        }
    };
    for (i, item) in pane_items.iter().enumerate() {
        view.insert(item, i)?;
    }
    view.insert(&PredefinedMenuItem::separator(app)?, pane_items.len())?;
    let after_panes = pane_items.len() + 1;
    for (i, item) in view_items.iter().enumerate() {
        view.insert(item, after_panes + i)?;
    }
    view.insert(
        &PredefinedMenuItem::separator(app)?,
        after_panes + view_items.len(),
    )?;
    Ok(menu)
}

#[tauri::command]
pub(crate) async fn workspace_set_action_states(
    app: AppHandle,
    states: std::collections::HashMap<String, bool>,
) -> Result<(), String> {
    // no native menu off macOS: the app's own shortcut handler checks its state
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, states);
        Ok(())
    }
    #[cfg(target_os = "macos")]
    set_enabled(&app, &states)
}

/// The page shows these panes: set the check marks of the native View menu to match. No native menu off macOS.
#[tauri::command]
pub(crate) async fn workspace_set_view_checks(
    app: AppHandle,
    checks: std::collections::HashMap<String, bool>,
) -> Result<(), String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, checks);
        Ok(())
    }
    #[cfg(target_os = "macos")]
    set_view_checks(&app, &checks)
}

#[cfg(target_os = "macos")]
fn set_view_checks(
    app: &AppHandle,
    checks: &std::collections::HashMap<String, bool>,
) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let view = view_menu(&menu)
        .map_err(|e| e.to_string())?
        .ok_or("Workbench View menu not installed")?;
    for (id, _, _) in PANE_ACTIONS {
        let Some(&on) = checks.get(*id) else { continue };
        let item = view
            .get(&format!("view-{id}"))
            .ok_or("pane action not installed")?;
        item.as_check_menuitem()
            .ok_or("unexpected pane menu item")?
            .set_checked(on)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn set_enabled(
    app: &AppHandle,
    states: &std::collections::HashMap<String, bool>,
) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let file = file_menu(&menu)
        .map_err(|e| e.to_string())?
        .ok_or("Workbench File menu not installed")?;
    for (id, _, _) in ACTIONS {
        let Some(&enabled) = states.get(*id) else {
            continue;
        };
        let item = file
            .get(&format!("workspace-{id}"))
            .ok_or("workspace action not installed")?;
        item.as_menuitem()
            .ok_or("unexpected workspace menu item")?
            .set_enabled(enabled)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub(crate) fn dispatch(app: &AppHandle, event: tauri::menu::MenuEvent) {
    let id = event.id().as_ref();
    if let Some(action) = id.strip_prefix("workspace-") {
        let _ = app.emit_to("main", "workbench-workspace-action", action);
    } else if let Some(action) = id.strip_prefix("view-") {
        let _ = app.emit_to("main", "workbench-view-action", action);
    }
}
