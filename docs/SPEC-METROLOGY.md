# Measurement specification

The 0.8.x line is in field calibration. Reports carry the workload revision, the
score scale, the build optimization level and the measurement environment.
The current workload is Suite revision 9. Historical revisions remain replayable.
Revision 8 was introduced in 813f9d7 and revision 9 in b8da4b5. The changes
preserved the Native Index operation mix, divisor and grade cutoffs. Revision 8
also reformatted the SHA output store while preserving the same digest.

| Suite | Measurement change |
| --- | --- |
| 7 | Preserved the SHA-256 operation and added ARM SHA2 dispatch. Added the actual compiler optimization level and disk access patterns to report provenance. |
| 8 | Aligned eligible Linux pointer-chase mappings to the kernel PMD page size. Added phase-aware CPU PSI attribution and revised memory evidence requirements. |
| 9 | Added supervised phase budgets, adaptive disk preparation and opt-in Rust HTTP(S) measurement. |

## CPU

The Native Index uses a seeded SHA-256 operation on 4 KiB, a dependent
1,024-step lookup into a 1 MiB private table, and an eight-lane FP64 dot product on
512 pairs. The scalar, x86 AVX2/FMA and ARM NEON implementations use the same
lane order and final reduction. SHA backend selection is separate. RustCrypto is
the reference, with SHA-NI dispatch where supported on x86 and an
instruction-accelerated implementation on eligible ARM systems. The same
scaling divisor of 24 applies to operations per second on all architectures.

Quick and full native warmups target 300 ms and 800 ms respectively. Warmup is
outside the measurement window. Simple and Audit both target 250 ms per slice,
or eight slices in a 2 s window. Scheduler delays can reduce the number of
usable slices. Multicore scoring and sustained throughput use the actual
duration of measured intervals of at least 225 ms and interpolate the median
between the two middle values when the count is even. Long runs report
sustained throughput after the burst window. The sustained P95 floor is the
nearest-rank P05 of throughput. With at least eight eligible sustained slices,
the jitter count tracks slices at least 15% below the sustained P75. Reports
before v0.8.3 used the lower middle value for sustained P50 and counted slices
more than 30% below it. Earlier Audit reports can also use 500 ms slices,
which affect the median and reported spread. Report the actual CPU kernel,
SHA backend, worker count, duration and spread. Native scores from
optimization level 0 are ungraded.

Configuration and terminal view are independent. The default Quick workload
measures 2 s single-core and 6 s multicore, including with the Audit view.
Full typically measures 6 s single-core and 24 s multicore. View selection
alone preserves the profile's artifact policy.

Frequency drop compares the measured peak in the first quarter of available
frequency slices with the interpolated median of the final half. Sustained
decay is unavailable when the early mean trails the sustained mean or the
CPU benchmark reports noisy confidence.

## Memory

The effective budget is the lesser of 25% of available RAM and 2 GiB, rounded
down to the page size. Uncertain headroom uses a small budget. Below 128 MiB of
known headroom the bandwidth workload yields InsufficientMemory. Size and
thread fields describe actual allocations.

Read, Write and Copy are separate streaming workloads. Each bandwidth array
targets at least four times the LLC visible to its workers when the budget
allows. Cache-limited allocations and unknown cache topology are reported as
such. Pointer chase uses a seeded dependent chain on 64-byte nodes. Its DRAM
target is max(64 MiB, 4 × local LLC). A measurement receives the DRAM label only
with known cache coverage and a large enough working set.

Linux requests THP for eligible mappings. The common PMD size is 2 MiB. Use the
size exposed by the running kernel and align both mapping and eligible
working-set length to it. Record observed PMD backing before and after
measurement independently from the allocation advice. Darwin uses its measured
cache geometry and reports Linux THP probes as unsupported.

## Disk

The isolated 4 KiB random mixed read/write probes at QD1 and QD4 supply
low-queue tail latency. The 4 KiB, 64 KiB, 512 KiB and 1 MiB matrix measures
throughput. Rows record access pattern and effective queue depth. Large-block
tail latency is diagnostic throughput context.

A 500 ms preparation probe samples sequential write bandwidth and 4 KiB random
read IOPS. Explicit disk size still respects free-space limits. Preserve at
least 128 MiB free and cap the test file at half the available space.

| Observed capacity | Quick target | Audit target |
| --- | ---: | ---: |
| At least 150 MB/s and 500 IOPS | 256 MiB | 1024 MiB |
| At least 30 MB/s and 500 IOPS | 128 MiB | 512 MiB |
| Below either floor or unverified | 32 MiB | 128 MiB |

Preflight can further restrict the starting target. Slow and unverified disks
use time-bounded native workloads. Direct preparation limits page-cache
pressure, and the supervised disk phase cleans its private workspace. The
actual engine, cache bypass, adaptive reason and completed workloads drive
interpretation.

`preflight.skip_disk` records whether the disk workload was ruled out before
execution, including when the user passes `--skip-disk`. The disk result and
stage status record the reason and any later failure or budget exhaustion.

## Load attribution and rating

System PSI can be generated by the benchmark itself. Classify multi-core PSI as
self-induced only when workers saturate the effective CPU capacity and the
idle, applicable single-core PSI, multi-core CV and sustained floor support
that interpretation. CPU contention still considers independent steal and
cgroup throttling. Missing phase evidence leaves attribution unknown.

| Observation | WATCH | WARN |
| --- | ---: | ---: |
| Host steal | ≥ 2% | ≥ 5% |
| Relevant CPU PSI | ≥ 5% | ≥ 15% |
| Cgroup throttled time | ≥ 2% | ≥ 10% |
| Verified DRAM latency | > 160 ns, or > 130 ns with memory pressure | > 230 ns |
| 4 KiB low-queue P99 | > 5 ms | > 20 ms |
| Network retransmits | ≥ 2,000 | ≥ 15,000 |

Scoring also considers evidence quality, missing workloads and metric-specific
gates. The source of the complete rule set is
[the scoring thresholds](../crates/yabs-scoring/src/thresholds.rs) and
[the subsystem rules](../crates/yabs-scoring/src/rules).

| Minimum score | C | B | A | S | S+ |
| --- | ---: | ---: | ---: | ---: | ---: |
| Native Index | 800 | 1400 | 2200 | 3400 | 4800 |
| Geekbench 5 | 500 | 850 | 1350 | 1950 | 2500 |
| Geekbench 6 and 7 | 600 | 1050 | 1650 | 2400 | 3200 |

D is the bottom assigned grade in the current wire vocabulary. The profiles
for S+ through D are Apex, Flagship, High-End, Upper Mid-Range, Mid-Range and
Entry-Level. An ungraded CPU has profile Constrained.

## Comparing measurements

Native Index scores from the audited suite revisions 7–9 are comparable. Diff
warns about a different suite within that range. Other cross-revision pairs or
a score-scale mismatch block CPU percentages. Workload and environment
differences still appear alongside the comparison. The CPU noise band is
2 × hypot(CV base, CV target). When either CV is missing, use 3%. A change
within the band is noise. Non-CPU core metrics use the 3% default tolerance.
Stability observations are diagnostic. Regression mode compares network
medians across matched reachable endpoints with a measurement in both reports.
Missing observations and undefined percentages remain explicit.
