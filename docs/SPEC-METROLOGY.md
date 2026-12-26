# Measurement specification

Reports carry the workload revision, score scale, build optimization level and
measurement environment. The current workload is Suite revision 11. Historical revisions remain replayable.
Revision 8 was introduced in 813f9d7 and revision 9 in b8da4b5. The changes
preserved the Native Index operation mix, divisor and grade cutoffs. Revision 8
also reformatted the SHA output store while preserving the same digest.

| Suite | Measurement change |
| --- | --- |
| 7 | Preserved the SHA-256 operation and added ARM SHA2 dispatch. Added the actual compiler optimization level and disk access patterns to report provenance. |
| 8 | Aligned eligible Linux pointer-chase mappings to the kernel PMD page size. Added phase-aware CPU PSI attribution and revised memory evidence requirements. |
| 9 | Added supervised phase budgets, adaptive disk preparation and opt-in Rust HTTP(S) measurement. |
| 10 | Added the six-kernel Native Index v2 workload and per-kernel normalized CPU telemetry. |
| 11 | Added two vector workloads, a third scoring pillar and sixteen slices per round. |

## CPU

Each completed work unit contributes to its kernel's physical throughput.

| Kernel | One work unit |
| --- | --- |
| `int_compress` | Compress, decode and verify a 32 KiB block. |
| `int_parse` | Lex, parse and evaluate a nested expression document with 48 records. |
| `int_graph` | Find exact shortest distances for the 512 closest vertices from one source in a weighted road graph. |
| `int_query` | Sort, hash-join, filter and group a batch of 2,048 records. |
| `fp_gemm_filter` | Multiply two 64 × 64 FP32 matrices, then convolve and tone-map the result. |
| `fp_raytrace` | Trace and shade a 16 × 16 tile with up to two reflections. |
| `ai_int8_gemm` | Compute a 64 × 64 signed INT8 matrix product with exact i32 accumulation. |
| `vec_img_conv` | Apply a separable FP32 5 × 5 Gaussian and a Sobel stencil to one padded 96 × 96 image. |

The Int, FP and AI subscores are geometric means of
`2500 × kernel_ops_per_sec / REF_OPS_V3[kernel]` within each group. Both phases
use `Int^0.50 × FP^0.30 × AI^0.20`. All processors use the same constants.
Each of the two AI kernels contributes 10% to the composite's geometric weight.
The INT8 kernel dispatches to VNNI or AVX2 on x86-64 and DotProd or NEON
on AArch64, with portable scalar fallback. AVX2 separates the sign bit so
pairwise additions cannot saturate. The image kernel dispatches to AVX2+FMA
or NEON. Its integer pixels and dyadic coefficients give matching FP32
results across paths. The NEON image implementation schedules four adjacent
vectors together, reuses diagonal differences in the Sobel gradients, and
applies the two Gaussian scale factors after computing the edge magnitude.
All unscaled intermediates fit exactly in FP32. Fixed work units verify
complete output outside the timed AI slices.

The v3 reference combines Release single-core throughput from EPYC 7763,
9V74, 9V45 and Apple M4 Pro. The [archived observations and targets](../ops/cpu_v3_phase2_samples.json)
are the inputs to the [offline calibration script](../ops/calibrate_cpu_v3.py).
It chooses the common score scale by minimizing the largest absolute log
error against the host targets. It then minimizes the largest within-host
kernel score ratio without changing that common scale. Relative composite
scores follow measured throughput and the pillar weights on every ISA.
The report's `method.native_kernel` records `avx2_fma_vnni` when VNNI handles
INT8 and AVX2/FMA handles FP32, and `avx512_vnni` when VNNI is paired with
scalar FP32. Diff treats the preliminary 40/25/35 and calibrated 50/30/20
v3 score labels as different CPU calibrations.

### Historical revision 10 calibration

Native Index v2 used the first six kernels and a 65% integer, 35% FP
weighted geometric mean. Its historical fit used the six observed
throughputs below in kernel order. The fit minimizes
per-kernel log error across equally weighted hosts, then applies the lowest
scale adjustment that keeps the M4 Pro prediction at or above 3,600.
A common set of constants changes the overall scale by the same factor on
every host. Relative gaps between hosts are determined by their measured
throughput.

| CPU | Target | Compress | Parse | Graph | Query | GEMM/filter | Raytrace |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Apple M4 Pro (Full Release) | 3800 | 9108.2 | 90485.9 | 19220.4 | 26035.9 | 18625.8 | 12483.5 |
| AMD EPYC 9V45 | 2300 | 7392.4 | 54481.8 | 15232.7 | 15023.9 | 18645.5 | 5658.0 |
| AMD EPYC 9V74 | 1900 | 6358.4 | 42276.6 | 11977.4 | 12844.8 | 14097.4 | 4970.6 |
| AMD EPYC 7763 | 1500 | 5210.1 | 33232.1 | 10353.6 | 11394.8 | 11623.5 | 4917.9 |
| Intel Xeon 8573C | 1650 | 4690.3 | 36941.3 | 9636.1 | 10321.8 | 13041.8 | 5145.9 |
| Intel Xeon Skylake | 1050 | 4587.3 | 26284.9 | 7627.1 | 9768.4 | 4328.2 | 3995.9 |

Each throughput is measured in work units per second. GEMM/filter already
completes a full work unit in about 54–231 µs on these hosts. Runs record
the active FP32 implementation, the build optimization level and seeded
checksums. Native scores from opt-level 0 are ungraded.

### Timing and telemetry

Each phase warms up all kernels before measurement. A v3 round executes the
eight kernels in order with two 187.5 ms slices each. Quick measures 3 s single-core
and 6 s multi-core. Full measures 6 s and 24 s respectively. Soak measures 6 s and 120 s
by default, preserving the same per-worker memory limits. Reduced windows
shorten all slices while retaining the full kernel order. At each slice, workers
execute independent work units with shared immutable inputs and private scratch.
Terminal view selection preserves the workload and artifact policy.

For the capacity estimate, count work in four equal wall-time bins per
slice without extra barriers. Charge any overrun to the last bin. In each
kernel pair, trim the two fastest and two slowest of eight bin rates and
average the middle four. If a zero remains in the middle, use total work
over elapsed time for that pair to preserve sustained stalls.

Decide separately for the single-core and multi-core phases. Accept
duration-weighted trimmed estimates only if the raw normalized IQR is
at most 5% and at most one quarter of all complete kernel pairs gain
more than 2% from trimming. Otherwise use total work over actual elapsed
time for every kernel and the phase as a whole. This preserves recurring
quota stalls even when every slice is equally slow. The pillar formula
and reference rates are unchanged.

The recorded per-round throughputs and the stability series retain every
completed work unit and the actual wall time. Divide each slice throughput
by its kernel's untrimmed throughput across all complete rounds and
multiply by the composite calculated from those same untrimmed rates.
CV, IQR, P50, P95 floor and decay use these original normalized slices. The report's timeline projects
overlapping system observations onto the CPU slice grid. Steal and frequency
are weighted by coverage, and throttle counter deltas are prorated by interval
overlap. For four or more rounds,
decay compares the first two rounds with the last two. At 45 seconds or
more it compares the first two to the last four, and a decline of at least
20% triggers a sustained slowdown warning. Sustained statistics exclude
the first two rounds. Display timelines exceeding 120 points are grouped
into round-sized or larger buckets. Raw slices still drive all statistics. The jitter count
tracks sustained slices at least 15% below the sustained P75. The P95 floor
is the nearest-rank P05. Frequency drop compares the measured peak in the
first quarter of frequency slices with the median of the final half.

Confidence normally drops to Moderate at 8% CV and Noisy at 15%.
A single-core CV in [8%, 15%) can retain High confidence only when both
IQRs are at most 2%, multi-core CV is below 3% and the sustained floor
drops at most 5%. Report that isolated variance in Notes. An IQR of
10% / 20% or a sustained floor drop of 20% / 30% independently requires
at least Moderate / Noisy respectively. Health alerts still use the raw
observations.

## Memory

The effective budget is the lesser of 25% of available RAM and 2 GiB, rounded
down to the page size. At or below 384 MiB of effective available memory,
the sequential latency and bandwidth stages each use at most 32 MiB and
do not request transparent huge pages. Uncertain headroom uses a small budget. Below 128 MiB of
known headroom the bandwidth workload yields InsufficientMemory. Size and
thread fields describe actual allocations.

After an untimed warmup, run seven rounds of Read, Write and Copy with
95 ms per workload, finishing whole passes. Divide all workers' bytes
by the interval from the first start to the last finish. Count both
arrays for Copy. Report the median and population CV across complete
rounds, requiring at least three if time runs out. If the highest of
the three measured CVs reaches 20%, include it in the verdict notes.
This does not affect the memory grade or health status. The bandwidth target
sizes both arrays for the active cache domains. A working set within 5% of
that target supports cache bypass when affinity is verified and pointer chase
measured at least twice the local LLC.

Pointer chase uses one cycle of 64-byte nodes. A seeded four-round
Feistel permutation relabels the positions of a sequential cycle.
For each physical node, invert the permutation to find its position,
advance one position with wraparound, and permute back to the next node.
Both directions use cycle walking for non-power-of-two node counts.
This builds the ring in one sequential write pass without a shuffle
buffer. Timed loads follow the resulting random byte offsets.
A scoped worker pins to one allowed
CPU where supported. Measure a feasible DRAM target first, followed by
the smallest working set, the first LLC point and the 128 KiB reference.
Sort completed samples by size before comparing adjacent tiers.

Seven consecutive windows follow the same dependent chain. Through
64 MiB they cover at least one full cycle in total. For larger rings
the minimum timed hop count stops growing at the 64 MiB value. The
shuffle still spans the entire mapping, so the sampled path visits
distinct random lines across pages until it wraps. Global random
traversal includes translation costs, including nested paging on VMs.
Report the median and observed min and max without imposing a cache
hierarchy. When time is short, reduce the window duration while retaining
the minimum hop count. Skip points that cannot complete all seven
windows within the shared latency budget.

The default latency and combined memory limits are 2.4 s and 5.5 s.
For a feasible, aligned DRAM point of at least 512 MiB, add 4 ms per
MiB to both limits, capped at the worker's remaining time beyond 5.5 s.
This leaves the bandwidth reserve intact. Shorter worker deadlines
always take precedence.
The DRAM target is max(64 MiB, 4 × local LLC). A measurement receives the DRAM label only
with known cache coverage and a large enough working set.

Linux requests THP for eligible mappings. The common PMD size is 2 MiB. Use the
size exposed by the running kernel and align both mapping and eligible
working-set length to it. For DRAM, write one byte per PMD before building
the ring. Measure the faulting thread's CPU time with `CLOCK_THREAD_CPUTIME_ID`
so a vCPU scheduling pause alone cannot trigger the per-page guard.
Withdraw huge-page advice for remaining faults if one write consumes
over 20 ms of thread CPU time or three consecutive writes each consume
over 5 ms. Scale these thresholds in proportion to PMD sizes above 2 MiB.

To bound time spent waiting on reclaim, also check elapsed wall time
between faults. Allow at most one third of the remaining latency budget
or the greater of 800 ms and 2 ms per MiB, whichever is smaller. If the
thread CPU clock is unavailable, use only this cumulative guard. Report
BudgetExceeded for the advice if withdrawal succeeds.
Record observed PMD backing before and after measurement
independently from the allocation advice. Darwin uses its measured cache
geometry and reports Linux THP probes as unsupported.

## Disk

The isolated 4 KiB random mixed read/write probes at QD1 and QD4 supply
low-queue tail latency. The 4 KiB, 64 KiB, 512 KiB and 1 MiB matrix measures
50/50 random read/write throughput. Rows record access pattern and effective
queue depth. Below 2,000 IOPS, a 4 KiB loaded P99 above 200 ms or a QD1 P99
above 8 ms caps the grade at D. Large-block P99 above 60 ms at high queue
depth is reported as a note.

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

After preflight and before CPU warmup, take three consecutive 200 ms quiet
windows. Use the median of the three PSI stall-time deltas as percentages
of actual elapsed time. In the same windows measure the median busy share
of aggregate /proc/stat ticks (user + nice + system + irq + softirq over
the first eight counters). Idle, I/O wait and steal enter only the denominator.
Missing or reset counters do not count as observations of zero.
System PSI can also be generated by the benchmark itself. Classify multi-core PSI as
self-induced only when workers saturate the effective CPU capacity and the
idle, applicable single-core PSI, multi-core CV and sustained floor support
that interpretation. CPU contention still considers independent steal and
cgroup throttling. Missing phase evidence leaves attribution unknown.

Attribute possible local background load only when measured steal is below 3%
and no cgroup throttling ≥ 2% is observed. Require a one-minute load ≥ 0.5
per logical CPU or quiet-window guest busy time ≥ 20%, together with
idle PSI ≥ 2%, single-core PSI ≥ 5% or non-self-induced multi-core PSI ≥ 5%.
Without independent evidence of guest work, report queue pressure without
assigning it to local workloads. If idle PSI is unavailable, retain the
one-minute load threshold as the fallback.
Retest when idle. Independent warning thresholds still apply.

When slow storage, limited space or low RAM reduces the test file to 256 MiB
or less, host caching can inflate large-block throughput.

| Observation | WATCH | WARN |
| --- | ---: | ---: |
| Host steal | ≥ 2% | ≥ 5% |
| Relevant CPU PSI | ≥ 5% | ≥ 15% |
| Cgroup throttled time | ≥ 2% | ≥ 10% |
| Verified DRAM latency | > 160 ns, or > 130 ns with memory pressure | > 230 ns |
| 4 KiB low-queue P99 | > 5 ms | > 20 ms |
| Estimated TCP retransmission rate | ≥ 1% | ≥ 15%, or ≥ 1% with a missing direction or either direction below 100 Mbps |
| Legacy retransmit count without rate | ≥ 2,000 | ≥ 15,000 |

For each iperf3 sender, divide retransmits by the estimated data segment
count (sent bytes divided by TCP MSS, rounded up, default MSS 1460 bytes).
If bytes are absent, use sender bitrate and measured or planned duration.
Record the higher directional percentage per endpoint as `retransmit_pct`.
The estimate can exceed 100% because a segment can be retransmitted more than once.

Network throughput uses the best completed path, averaging its upload and
download. In the 50–100 Mbps band a complete path must reach 50 Mbps
in both directions to earn C. Incomplete coverage, a slow regional path
or severe retransmissions keep a small port at D.
A failed regional route, a regional direction below 50 Mbps, or
a severe rate (legacy reports: more than 20,000 retransmissions) caps the grade at C. Severe retransmissions
combined with regional impairment cap it at D. HTTP-only runs cap the grade
at B and disclose the limits of that coverage in the verdict.

Scoring also considers evidence quality, missing workloads and metric-specific
gates. The source of the complete rule set is
[the scoring thresholds](../crates/yabs-scoring/src/thresholds.rs) and
[the subsystem rules](../crates/yabs-scoring/src/rules).

| Minimum score | C | B | A | S | S+ |
| --- | ---: | ---: | ---: | ---: | ---: |
| Native Index v2 and v3 | 850 | 1100 | 1450 | 2150 | 3500 |
| Native Index (revisions 7–9) | 800 | 1400 | 2200 | 3400 | 4800 |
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
