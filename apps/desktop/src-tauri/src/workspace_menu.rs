use tauri::AppHandle;
#[cfg(target_os = "macos")]
use tauri::{
    Emitter,
    menu::{Menu, MenuItemBuilder, PredefinedMenuItem, Submenu},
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
    ("attach", "Attach File…", None),
];

/// The View commands: the same list as `ui/src/view-commands.ts` (ids and labels). Change both together. They are always enabled: the
/// page applies them to the layout it has.
#[cfg(target_os = "macos")]
const VIEW_ACTIONS: &[(&str, &str)] = &[
    ("use-layout-default", "Use Layout as Default"),
    ("reset-layout", "Reset Layout"),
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
    for (i, item) in view_items.iter().enumerate() {
        view.insert(item, i)?;
    }
    view.insert(&PredefinedMenuItem::separator(app)?, view_items.len())?;
    Ok(menu)
}

#[tauri::command]
pub(crate) async fn workspace_set_actions_enabled(
    app: AppHandle,
    enabled: bool,
) -> Result<(), String> {
    // no native menu off macOS: the app's own shortcut handler checks its state
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, enabled);
        Ok(())
    }
    #[cfg(target_os = "macos")]
    set_enabled(&app, enabled)
}

#[cfg(target_os = "macos")]
fn set_enabled(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let Some(menu) = app.menu() else {
        return Ok(());
    };
    let file = file_menu(&menu)
        .map_err(|e| e.to_string())?
        .ok_or("Workbench File menu not installed")?;
    for (id, _, _) in ACTIONS {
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
