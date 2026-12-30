//! A result as the command line prints it: the verdict, then the failures.

use std::fmt::Write;

use super::{level::Level, outcome::Status, report::Report};

fn word(status: Status) -> &'static str {
    match status {
        Status::Pass => "Pass",
        Status::Fail => "FAIL",
        Status::NotJudged => "Not judged",
        Status::Stepped => "Stepped",
        Status::Pitch => "Pitch knob",
        Status::Exempt => "Exempt",
        Status::NotDeclared => "Not declared",
        Status::Info => "",
    }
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
        let _ = write!(out, "  FAIL {}: {}", failed.check, failed.value);
        if let Some(limit) = &failed.limit {
            let _ = write!(out, ", limit {limit}");
            if failed.provisional {
                out.push_str(" (provisional)");
            }
            if failed.no_reference {
                out.push_str(", no Elektron reference");
            }
        }
        if let Some(knob) = &failed.knob {
            let _ = write!(out, "  [{knob}]");
        }
        let _ = writeln!(out, "  ({})", failed.detail);
    }
    for test in &report.tests {
        let status = if test.passed { "Pass" } else { "FAIL" };
        let _ = writeln!(
            out,
            "  {status} test {}: {}  ({})",
            test.test, test.name, test.device
        );
        for failure in &test.failures {
            let _ = writeln!(out, "    {failure}");
        }
    }
    for line in &report.not_run {
        let _ = writeln!(out, "  Not run: {line}");
    }
    out
}
