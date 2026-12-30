//! Every value, folded away under the findings.

use std::fmt::Write;

use crate::{
    health::Reading,
    motion::{Row, grouped},
};

pub(super) fn knobs<'a>(rows: impl Iterator<Item = &'a Row>) -> String {
    let mut out = String::from(
        "<table><tr><th>Module</th><th>Knob</th><th>Motion</th><th>Click dB</th><th>Added</th><th>Zipper dB</th><th>Added</th>\
         <th>Dip dB</th><th>Change dB</th><th>Worst on</th></tr>",
    );
    for row in grouped(rows) {
        let cells = match (row.unjudged(), row.faults) {
            (None, Some(f)) => format!(
                "<td>{:.0}</td><td>{:+.0}</td><td>{:.0}</td><td>{:+.0}</td><td>{}</td><td>{}</td>",
                f.click.moving_db,
                f.click.excess_db(),
                f.zipper.moving_db,
                f.zipper.excess_db(),
                f.dip_db.map_or_else(|| "-".into(), |db| format!("{db:.0}")),
                row.change_db
                    .map_or_else(|| "-".into(), |db| format!("{db:.0}"))
            ),
            (why, _) => format!("<td colspan=\"6\">{}</td>", why.unwrap_or_default()),
        };
        let _ = write!(
            out,
            "<tr{}><td>{}</td><td>{}</td><td>{}</td>{cells}<td>{}, {}{}</td></tr>",
            if row.likely() { " class=\"f\"" } else { "" },
            row.module,
            row.knob,
            row.motion,
            row.device,
            row.stimulus,
            if row.struck { ", struck" } else { "" }
        );
    }
    out.push_str("</table>");
    out
}

pub(super) fn readings<'a>(all: impl Iterator<Item = &'a Reading>) -> String {
    let mut out = String::from(
        "<table><tr><th>Module</th><th>Check</th><th>Value</th><th>Device</th><th>Sound and setting</th><th>Path</th></tr>",
    );
    for r in all {
        let _ = write!(
            out,
            "<tr{}><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            if r.likely { " class=\"f\"" } else { "" },
            r.module,
            r.check.name(),
            r.value,
            r.device,
            r.on,
            r.path
        );
    }
    out.push_str("</table>");
    out
}
