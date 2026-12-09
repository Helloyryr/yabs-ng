# Report compatibility

The canonical run format is the Draft 7 [ReportV1 schema](../schema/yabs-report-1.schema.json).
It is a candidate for long-term stability during the 0.8.x field calibration.
The current wire version is 1.4.0. The tool version, report wire version and
Suite revision are independent.

- Minor schema updates may add optional fields. Document absent-field behavior,
  add a corresponding serde default, and keep the reader tolerant of unknown
  fields. Existing field names, types, units and meanings are permanent within
  the major version. Adding a closed enum member or redefining a field requires
  a new major after the candidate contract is frozen. During candidate
  calibration, the new `no_cpu_quota` reason and `Apex` tier extend the writer
  vocabulary. Use the current schema to validate these reports.
- Name new fields with their units. Common suffixes include `_bytes`, `_ms`,
  `_ns`, `_us`, and `_pct`. Consult the [unit inventory](../schema/README.md)
  before changing or reusing an existing field. Disk decimal MB/s and network
  decimal Mb/s are distinct units.
- Encode absent observations using the relevant `Metric::Unavailable` reason,
  `permission_denied`, or an optional field according to its contract.
  A measured zero must have evidence.
- Increment `suite_revision` for a change to workload semantics or normalization
  and describe why historical results can or cannot be compared.
- Publish one canonical spelling for each enum. Keep read-side aliases where a
  historical writer emitted a different spelling.

Rust replays the captured 0.8.0 and 0.8.1 reports and compares typed round trips.
The CLI exercises historical reports against the current reader and runs the
same Diff capability with incompatible algorithms and missing workloads. The
Python verifier accepts additive extensions by default. CI applies
`--strict-fields` to captured reports and current CLI output so a writer cannot
emit undocumented fields while old readers remain forward-compatible.

The Diff JSON is a separate command output. It describes comparability,
measured values, the signed percentage change, applicable noise bands, Verdict
and automation exit reason. It does not change the run report.
