use super::*;

fn item(id: &str, enabled: bool, checked: Option<bool>) -> Entry {
    Entry::Item {
        id: id.into(),
        arg: None,
        label: id.into(),
        accelerator: None,
        enabled,
        checked,
    }
}

fn recent(names: &[&str]) -> Entry {
    Entry::Submenu {
        label: "Open Recent".into(),
        enabled: true,
        items: names.iter().map(|n| item(n, true, None)).collect(),
    }
}

#[test]
fn a_changed_state_is_patched_and_a_changed_shape_is_drawn_again() {
    assert_eq!(
        change(&item("save", true, None), &item("save", true, None)),
        Change::None
    );
    assert_eq!(
        change(&item("save", true, None), &item("save", false, None)),
        Change::Patch
    );
    assert_eq!(
        change(
            &item("sidebar", true, Some(false)),
            &item("sidebar", true, Some(true))
        ),
        Change::Patch
    );
    // an item that gains a check is another kind of native item
    assert_eq!(
        change(
            &item("sidebar", true, None),
            &item("sidebar", true, Some(true))
        ),
        Change::Rebuild
    );
    assert_eq!(
        change(&item("save", true, None), &item("save-as", true, None)),
        Change::Rebuild
    );
    // the recent list: a disabled row becoming enabled is a patch, a longer list is not
    assert_eq!(change(&recent(&["a"]), &recent(&["a"])), Change::None);
    assert_eq!(
        change(&recent(&["a"]), &recent(&["a", "b"])),
        Change::Rebuild
    );
    assert_eq!(change(&recent(&["a"]), &recent(&["b"])), Change::Rebuild);
    assert_eq!(change(&recent(&["a"]), &Entry::Separator), Change::Rebuild);
}

#[test]
fn the_hosts_quit_is_not_a_page_command_and_a_page_command_named_like_it_stays_the_pages() {
    assert_eq!(chosen(HOST_QUIT), Some(Chosen::Quit));
    let page = Click {
        id: HOST_QUIT.into(),
        arg: None,
    };
    assert_eq!(
        chosen(&serde_json::to_string(&page).unwrap()),
        Some(Chosen::Page(page))
    );
    // an item of the standard menus
    assert_eq!(chosen("3"), None);
}
