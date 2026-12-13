# ReportV1

The canonical wire format is the JSON object written by `yabs-ng run --json-out`.
The [Draft 7 schema](yabs-report-1.schema.json) covers reports in schema major 1.
The current development build emits schema `1.4.0` and suite revision `10`. Schema versions identify report formats, while suite
revisions identify measurement methods. The project's 1.0 stability commitment
will follow cross-platform validation.

## Compatibility

- Schema major 1 preserves published field names, meanings, units and enum spellings. Minor versions can add fields. Readers must tolerate unknown object fields and treat an absent field from an older minor version as unavailable or use its documented default.
- Removing a field, changing its type or units, redefining an enum value or adding a value to a closed enum requires a new schema major. An incompatible major can still carry a readable measurement envelope. The CLI refuses to compare its performance data as ReportV1.
- The writer uses tagged observations. `{"state":"measured","value":0}` is a measurement. `{"state":"unavailable","value":"kernel_unexposed"}` gives the reason for a missing observation. `{"state":"permission_denied"}` has no value.
- Historical reports can still be read. Untagged legacy zeroes in migrated telemetry fields are treated as unknown because older writers used zero for missing counters. Grade aliases such as `SPlus` are accepted on read. Current reports use `S+`.
- `suite_revision` identifies workload semantics independently of the JSON format and product version. Revision 5 uses the same floating-point reduction order on scalar, AVX2/FMA and NEON. Revision 6 reports median slice performance and adds windowed CPU pressure, topology and confidence. Revision 7 accelerates the same SHA-256 workload on capable ARM CPUs and records optimization level, SHA-256 backend and disk access pattern. Native scores from opt-level 0 are ungraded. Diff permits Native Index comparison across suite revisions 7–9 with a suite warning when the CPU measurement methods match. Revision 10 introduces Native Index v2, with six fixed work units and per-kernel normalized telemetry. Revision 11 adds two `ai_simd` kernels and the optional `ai_single` / `ai_multi` subscores. Native CPU deltas require compatible suite revisions, score scales, native kernels and workload profiles. Known core-count or worker-count changes block multi-core deltas. Differences in virtualization, disk engine tiers and direct versus buffered I/O are disclosed in structured envelope checks.

## Units and platform observations

- Sizes ending in `_bytes` are bytes. Historical `buffer_mb` and `test_file_size_mb` are MiB. Durations and latency use the units in their field names.
- Memory throughput fields ending in `_gbps` are decimal GB/s. Disk bandwidth fields ending in `_bw_mbps` are decimal MB/s. Network fields ending in `_mbps` are megabits per second.
- On Linux, effective memory headroom uses `MemAvailable` and cgroup limits. On macOS it uses Mach free and inactive pages, capped at physical RAM. Mach already accounts for speculative pages in the free count. Linux-only PSI, steal, cgroup and THP observations are unavailable on macOS.
- Since schema `1.2.0`, `system.os` identifies the operating system and `cpu.score_scale` identifies the scoring scale. Native CPU runs record the actual implementation in `cpu.method.native_kernel`. Revision 10 can include `cpu.subscores` and six ordered `cpu.kernels` with measured iterations per second, scores and per-round throughputs. A checksum covers fixed seeded work units so repeated runs can reproduce it. The combined legacy `*_core_ops_per_sec` fields count completed work units across timed slices. Per-kernel rates are the inputs to the composite score.
- Suite revision 8 aligns Linux pointer-chase mappings to the kernel's PMD page size where available and revises CPU contention and memory latency scoring. Historical reports remain readable. A standard round in revision 10 uses twelve 250 ms CPU slices. Revision 11 uses sixteen 187.5 ms slices in both terminal modes.
- `stability.psi_cpu_some_pct` and `cpu_psi_basis` retain the historical system CPU PSI reading and its sampling basis. Native CPU runs additionally report `idle_cpu_psi_pct`, `single_core_cpu_psi_pct`, and `multi_core_cpu_psi_pct` using cumulative stall time over each phase. `cpu_psi_capacity` is schedulable CPU capacity capped by observed effective quota. `self_induced_cpu_psi: true` means the observed queueing is consistent with stable full load. An absent assessment means evidence was insufficient or the report predates this assessment.
- `memory.method.pmd_alignment_bytes` is the PMD alignment used for eligible Linux latency workloads. The before/after page coverage counters remain the source of truth for actual backing. `disk.engine_fallback_reason` records why an attempted or policy-restricted native io_uring path used the threaded engine instead.

The [fixtures](fixtures) exercise Linux grading and all three observation states, macOS with missing Linux telemetry, and previous v1.1 reports. Rust tests replay the scoring and test the JSON representation. The report crate uses the macOS fixture for its terminal snapshots.

Soak reports use `envelope.run_profile = "Soak"` with the existing suite and
Schema versions. When a timeline is compressed into buckets, each point has
an optional `sample_count`, `ops_score_floor`, and `peak_steal_pct`.
`ops_score` and `steal_pct` remain duration-weighted averages in those buckets.
The CPU statistics and `cpu.method.multi_slice_scores` still use the full
slice resolution. Official Geekbench runs may record the actual native
stability probe duration as `cpu.jitter_probe_window_ms`.

Additional cloud names use the optional `system.virt.layers.additional_cloud` field. The closed v1 `cloud` enum and existing grade spellings remain stable.

Suite revision 9 adds supervised stage budgets, adaptive disk sizing, and opt-in native HTTP(S) network measurements. Headroom limits, measurement state and network endpoint eligibility are recorded in the report.

`disk.psi_io_some_pct` covers the actual supervised disk window, including a
window ended by the wall-clock budget. Optional network node fields
`send_failure` and `recv_failure` explain a missing throughput direction.
They supplement `reachable`, `rtt_ms`, and the existing aggregate `status`;
historical reports can omit both fields. CPU scaling is omitted from newly
written single-thread runs.

Optional `network.manifest_source` records `remote`, `builtin`, or `custom`
after a network run selects its manifest. A regional iperf3 result can record
`all_mirrors_unreachable: true` after every candidate returns unreachable.
An absent value leaves that pool-wide conclusion unverified.

When low available RAM reduces the Full disk plan, the optional
`disk.adaptive_profile.low_ram_scaled_from_mib` records the original Full
target. The profile's `requested_mib` records the reduced target passed to
the storage probe, and `actual_mib` records the selected working set.

The 0.8.2 development contract declares two additional enum values. A known
unlimited CPU quota yields the reason `no_cpu_quota` in both cgroup throttling
observations. S+ emits `Apex` as its tier. Historical unavailable reasons and
historical `Flagship` tiers are still accepted on read.
