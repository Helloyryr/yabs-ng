# Contributing

Use the Rust toolchain pinned in `rust-toolchain.toml`. Put a failing regression
test, real sanitized fixture or output snapshot in place before implementing
the behavior.

## Add a probe

1. Identify the OS source and put its adapter in yabs-pal. Keep parsing
   functions testable against injected roots or text.
2. Return a typed value with units, including separate cases for measured
   zero, inaccessible data and unsupported platforms. Add fixtures for these
   cases before wiring the observation into the runner.
3. Place user-visible values in the report model and declare them in the
   schema. Render the value in yabs-report and keep rules in yabs-scoring.
   Follow the [report compatibility policy](docs/SCHEMA-COMPATIBILITY.md).

## Add an operating system

Implement the `Platform` fingerprint in yabs-pal and select it with explicit
target configuration. Reuse portable APIs where their meaning is consistent.
Use the generic fallback as the baseline for probes lacking native support.
Add parser or adapter fixtures and a CI compile check, then add native report
acceptance when a runner is available.

## Add a scoring reference

Place a measured report in
`crates/yabs-scoring/tests/fixtures/anchors`, or reference an existing
compatibility fixture from the index. Remove host identifiers and private
paths while preserving measured values, platform, engine, units and workload
revision. Record collection provenance and expected CPU grade, tier, profile
and health. Synthetic boundary cases belong in the rules tests and should be
identified as synthetic.

## Review snapshots and run gates

Regenerate the Diff snapshots with the following command after an intentional
presentation change. Review the full patch, including 88-column and 50-column
layouts. Other terminal snapshots are in `crates/yabs-report/tests/snapshots`.

~~~sh
UPDATE_DIFF_SNAPSHOTS=1 cargo test -p yabs-cli --test diff snapshots
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
shellcheck -s sh run.sh
sh ops/check_bootstrap.sh
python3 ops/test_bootstrap_signals.py
python3 ops/test_report_contract.py
python3 ops/verify_report_contract.py --strict-fields path/to/report.json
~~~

Run CI on the development branch to exercise the distro packages, native
targets and hostile-container contract. The public network smoke requires an
explicit workflow dispatch.
