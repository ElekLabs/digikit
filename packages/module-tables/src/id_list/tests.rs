use super::{id_change, DeclaredId, IdChange, IdKind};

const LIST: &str = "# committed\nmachine pluck\nparameter pluck decay\nparameter pluck color\n";

fn machine(id: &str) -> DeclaredId<'_> {
    DeclaredId {
        kind: IdKind::Machine,
        unit: "",
        id,
        keeps_level: false,
    }
}

fn knob(id: &str) -> DeclaredId<'_> {
    DeclaredId {
        kind: IdKind::Parameter,
        unit: "pluck",
        id,
        keeps_level: false,
    }
}

fn change<'a>(declared: &[DeclaredId<'a>]) -> Option<IdChange<'a>> {
    id_change(LIST, declared)
}

#[test]
fn the_same_ids_pass() {
    let same = [machine("pluck"), knob("decay"), knob("color")];
    assert_eq!(change(&same), None);
}

#[test]
fn an_added_id_is_a_line_to_add() {
    let added = [machine("pluck"), knob("decay"), knob("color"), knob("tone")];
    assert_eq!(change(&added), Some(IdChange::Unlisted(knob("tone"))));
}

#[test]
fn an_id_removed_renamed_or_reordered_is_refused() {
    let removed = [machine("pluck"), knob("decay")];
    assert_eq!(change(&removed), Some(IdChange::Removed(knob("color"))));
    let first_gone = [machine("pluck"), knob("color")];
    assert_eq!(change(&first_gone), Some(IdChange::Removed(knob("decay"))));
    let renamed = [machine("pluck"), knob("length"), knob("color")];
    assert_eq!(
        change(&renamed),
        Some(IdChange::Renamed(knob("decay"), knob("length")))
    );
    let reordered = [machine("pluck"), knob("color"), knob("decay")];
    assert_eq!(change(&reordered), Some(IdChange::Reordered(knob("decay"))));
    assert_eq!(change(&[]), Some(IdChange::Removed(machine("pluck"))));
}

#[test]
fn a_line_that_names_no_id_is_refused() {
    assert_eq!(
        id_change("parameter pluck\n", &[]),
        Some(IdChange::BadLine("parameter pluck"))
    );
}

#[test]
fn a_changed_keeps_level_moves_a_place_and_is_refused() {
    let mut color = knob("color");
    color.keeps_level = true;
    let declared = [machine("pluck"), knob("decay"), color];
    assert_eq!(change(&declared), Some(IdChange::Moved(knob("color"))));
    let list = "machine pluck\nparameter pluck decay\nparameter pluck color keeps-level\n";
    assert_eq!(id_change(list, &declared), None);
}
