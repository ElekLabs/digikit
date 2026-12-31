//! A result as the command line prints it: the verdict, then the failures.

use std::fmt::Write;

use super::{
    level::Level,
    outcome::{Outcome, Status},
    report::Report,
};

fn word(status: Status) -> &'static str {
    match status {
        Status::Pass => "Pass",
        Status::Fail => "FAIL",
        Status::NotJudged => "Not judged",
        Status::NotRun => "Not run",
        Status::Stepped => "Stepped",
        Status::Pitch => "Pitch knob",
        Status::Exempt => "Exempt",
        Status::NotDeclared => "Not declared",
        Status::Info => "",
    }
}

/// One failed or unjudged check on a line.
pub(super) fn finding(outcome: &Outcome) -> String {
    let mut out = format!("{}: {}", outcome.check, outcome.value);
    if let (Status::Fail, Some(limit)) = (outcome.status, &outcome.limit) {
        let _ = write!(out, ", limit {limit}");
        if outcome.provisional {
            out.push_str(" (provisional)");
        }
        if outcome.no_reference {
            out.push_str(", no Elektron reference");
        }
    }
    if let Some(knob) = &outcome.knob {
        let _ = write!(out, "  [{knob}]");
    }
    if !outcome.detail.is_empty() {
        let _ = write!(out, "  ({})", outcome.detail);
    }
    out
}

pub fn text(report: &Report) -> String {
    let mut out = format!(
        "{} {}  level: {}\n",
        report.module,
        report.version,
        report.verdict.reached.map_or("none", Level::name)
    );
    for level in &report.verdict.levels {
        let _ = write!(out, "  {:<10} {}", level.level.name(), word(level.status));
        if level.failures > 0 {
            let _ = write!(out, ", {} failures", level.failures);
        }
        if level.not_judged > 0 {
            let _ = write!(out, ", {} not judged", level.not_judged);
        }
        if level.provisional {
            out.push_str(" (provisional limits)");
        }
        out.push('\n');
    }
    for failed in report.outcomes.iter().filter(|o| o.status == Status::Fail) {
        let _ = writeln!(out, "  FAIL {}", finding(failed));
    }
    for test in &report.tests {
        let _ = writeln!(
            out,
            "  {} test {}: {}  ({})",
            word(test.status),
            test.test,
            test.name,
            test.device
        );
        for note in &test.notes {
            let _ = writeln!(out, "    {note}");
        }
    }
    for line in &report.not_run {
        let _ = writeln!(out, "  Not run: {line}");
    }
    out
}
