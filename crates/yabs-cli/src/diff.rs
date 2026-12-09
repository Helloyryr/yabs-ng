use std::fs::File;
use std::io::{BufReader, Write};
use std::path::Path;
use std::process::ExitCode;

use yabs_core::bench_model::ReportV1;
use yabs_core::diff::{compare, Mode};

use crate::cli::{DiffArgs, DiffMode};

fn read_report(path: &Path) -> Result<ReportV1, String> {
    let input = File::open(path).map_err(|err| format!("cannot open {}: {err}", path.display()))?;
    let report: ReportV1 = serde_json::from_reader(BufReader::new(input))
        .map_err(|err| format!("invalid benchmark report {}: {err}", path.display()))?;
    if !ReportV1::supports_schema_version(&report.schema_version) {
        return Err(format!(
            "unsupported report schema version {:?} in {}",
            report.schema_version,
            path.display()
        ));
    }
    Ok(report)
}

fn execute(args: DiffArgs) -> Result<u8, String> {
    let threshold = args.regression_threshold_pct.or(args.fail_on_regression);
    if threshold.is_some_and(|pct| !pct.is_finite() || pct <= 0.0) {
        return Err("regression threshold must be finite and greater than zero".into());
    }

    let base = read_report(&args.base)?;
    let target = read_report(&args.target)?;
    let mode = match args.mode {
        DiffMode::Compare => Mode::Compare,
        DiffMode::Regression => Mode::Regression,
    };
    let result = compare(&base, &target, mode, threshold, args.fail_on_drift);
    let mut stdout = std::io::stdout().lock();
    let write_result = if args.json {
        serde_json::to_writer_pretty(&mut stdout, &result).map_err(|err| err.to_string())?;
        writeln!(stdout)
    } else {
        let text = if args.markdown {
            yabs_report::diff::markdown(&result)
        } else {
            yabs_report::diff::terminal(&result, args.ascii)
        };
        stdout.write_all(text.as_bytes())
    };
    write_result.map_err(|err| format!("cannot write diff: {err}"))?;
    Ok(result.exit_code())
}

pub fn run(args: DiffArgs) -> ExitCode {
    match execute(args) {
        Ok(code) => ExitCode::from(code),
        Err(err) => {
            eprintln!("yabs-ng diff: {err}");
            ExitCode::FAILURE
        }
    }
}
