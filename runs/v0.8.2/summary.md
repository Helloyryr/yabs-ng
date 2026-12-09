# YABS-NG v0.8.2 Distribution Package Smoke Tests

**Version:** `v0.8.2` · **Ref:** `v0.8.2` · **Commit:** `1f6ba25` · **Date (UTC):** `2026-12-09 16:59 UTC` · **Installation and smoke tests passed:** `19/19` · **Workflow:** [GitHub Actions Run](https://github.com/Helloyryr/yabs-ng/actions/runs/48353627769)

Each container uses the runner kernel and runs a short CPU-only measurement. Scores are observations on the assigned runners.

| Smoke test | Image | Pkg | Detected Distro | CPU Model | Topology | SC | MC | Scaling | SC CV% | Virt Stack | Steal | CPU PSI | Freq Drop | Verdict |
| :---: | :--- | :---: | :--- | :--- | :--- | ---: | ---: | ---: | ---: | :--- | ---: | ---: | ---: | :--- |
| PASS | `ubuntu:22.04` | `deb` | Ubuntu 22.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2P/4L | 2515.9 | 8451.4 (4T) | 3.36x | 0.5% | Docker │ Hyper-V │ Azure | 0.0% | 1.9% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `ubuntu:24.04` | `deb` | Ubuntu 24.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2P/4L | 2497.4 | 8345.4 (4T) | 3.34x | 0.4% | Docker │ Hyper-V │ Azure | 0.0% | 2.1% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `ubuntu:26.04` | `deb` | Ubuntu 26.04.1 LTS | AMD EPYC 7763 64-Core Processor | 2P/4L | 2505.1 | 7063.3 (4T) | 2.82x | 0.1% | Docker │ Hyper-V │ Azure | 0.0% | 15.7% | N/A | CPU [A · WARN] · High-End (CPU-Only) |
| PASS | `debian:11` | `deb` | Debian GNU/Linux 11 (bullseye) | Intel(R) Xeon(R) 6975P-C | 2P/4L | 4334.4 | 11239.2 (4T) | 2.59x | 0.1% | Docker │ Nitro │ AWS | 0.0% | 6.0% | N/A | CPU [S · WATCH] · Flagship (CPU-Only) |
| PASS | `debian:12` | `deb` | Debian GNU/Linux 12 (bookworm) | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3908.4 | 10619.8 (4T) | 2.72x | 0.4% | Docker │ Hyper-V │ Azure | 0.0% | 2.9% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:13` | `deb` | Debian GNU/Linux 13 (trixie) | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3888.9 | 10773.4 (4T) | 2.77x | 0.6% | Docker │ Hyper-V │ Azure | 0.0% | 1.8% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:8` | `rpm` | Rocky Linux 8.10 (Green Obsidian) | Intel(R) Xeon(R) 6975P-C | 2P/4L | 4623.0 | 11734.0 (4T) | 2.54x | 0.1% | Docker │ Nitro │ AWS | 0.0% | 1.8% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:9` | `rpm` | Rocky Linux 9.9 (Blue Onyx) | AMD EPYC 7763 64-Core Processor | 2P/4L | 2538.5 | 8571.5 (4T) | 3.38x | 1.2% | Docker │ Hyper-V │ Azure | 0.0% | 2.0% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `rockylinux/rockylinux:10` | `rpm` | Rocky Linux 10.3 (Red Quartz) | AMD EPYC 9V74 80-Core Processor | 2P/4L | 2860.5 | 8312.7 (4T) | 2.91x | 1.8% | Docker │ Hyper-V │ Azure | 0.0% | 1.8% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `almalinux:8` | `rpm` | AlmaLinux 8.10 (Cerulean Leopard) | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3788.6 | 10735.0 (4T) | 2.83x | 0.2% | Docker │ Hyper-V │ Azure | 0.0% | 2.1% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:9` | `rpm` | AlmaLinux 9.9 (Chartreuse Bobcat) | AMD EPYC 7763 64-Core Processor | 2P/4L | 2523.2 | 8388.0 (4T) | 3.32x | 0.4% | Docker │ Hyper-V │ Azure | 0.0% | 6.0% | N/A | CPU [A · WATCH] · High-End (CPU-Only) |
| PASS | `almalinux:10` | `rpm` | AlmaLinux 10.3 (Mauve Lion) | AMD EPYC 7763 64-Core Processor | 2P/4L | 2542.6 | 7718.0 (4T) | 3.04x | 0.1% | Docker │ Hyper-V │ Azure | 0.0% | 12.5% | N/A | CPU [A · WATCH] · High-End (CPU-Only) |
| PASS | `quay.io/centos/centos:stream9` | `rpm` | CentOS Stream 9 | AMD EPYC 9V45 96-Core Processor | 2P/4L | 4807.0 | 12309.5 (4T) | 2.56x | 0.6% | Docker │ Hyper-V │ Azure | 0.0% | 2.0% | N/A | CPU [S+ · PASS] · Apex (CPU-Only) |
| PASS | `oraclelinux:9` | `rpm` | Oracle Linux Server 9.9 | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3894.9 | 10686.0 (4T) | 2.74x | 0.7% | Docker │ Hyper-V │ Azure | 0.0% | 1.7% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `amazonlinux:2023` | `rpm` | Amazon Linux 2023.12.20261127 | AMD EPYC 9V74 80-Core Processor | 2P/4L | 2789.0 | 8216.9 (4T) | 2.95x | 0.2% | Docker │ Hyper-V │ Azure | 0.0% | 1.7% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `fedora:latest` | `rpm` | Fedora Linux 45 (Container Image) | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3765.2 | 10769.0 (4T) | 2.86x | 0.3% | Docker │ Hyper-V │ Azure | 0.0% | 1.9% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `opensuse/leap:latest` | `rpm` | openSUSE Leap 16.1 | Intel(R) Xeon(R) 6975P-C | 2P/4L | 4605.9 | 11784.3 (4T) | 2.56x | 0.2% | Docker │ Nitro │ AWS | 0.0% | 1.4% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `alpine:latest` | `apk` | Alpine Linux v3.25 | Intel(R) Xeon(R) 6975P-C | 2P/4L | 4625.1 | 10890.7 (4T) | 2.35x | 0.3% | Docker │ Nitro │ AWS | 0.0% | 1.5% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `archlinux:latest` | `arch` | Arch Linux | AMD EPYC 9V45 96-Core Processor | 2P/4L | 4712.3 | 13284.8 (4T) | 2.82x | 5.0% | Docker │ Hyper-V │ Azure | 0.0% | 1.8% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |

## Detailed Terminal Outputs

<details>
<summary>[PASS] ubuntu:22.04 (Ubuntu 22.04.5 LTS) — SC 2515.9 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Ubuntu 22.04.5 LTS │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2516 (±0.5%) │ Multi 8451 (4T · 3.36x) [Native · AVX2]
  Contention  : None observed (1.9% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [A · PASS]
  Profile     : High-End · [PASS] No instability observed
  Best For    : High-concurrency APIs, CI/CD builds, and compute workers
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] ubuntu:24.04 (Ubuntu 24.04.5 LTS) — SC 2497.4 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Ubuntu 24.04.5 LTS │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2497 (±0.4%) │ Multi 8345 (4T · 3.34x) [Native · AVX2]
  Contention  : None observed (2.1% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [A · PASS]
  Profile     : High-End · [PASS] No instability observed
  Best For    : High-concurrency APIs, CI/CD builds, and compute workers
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

Audit view

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [Audit · CPU-Only] · Performance Instrument    2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Environment & Provenance)
  Binary SHA256     : 9ccb3563e3e05bd54072bac0136c7e07ef58876c817af5c76f171c93809cc585
  Isolation         : SharedLightweight (Sampler shares CPUs with the workload)
                      Overhead: 0.0300%
  Kernel / OS       : 7.0.0-1020-azure (x86_64) │ Ubuntu 24.04.5 LTS
  Cgroup Quota      : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA     : unknown │ NUMA [0]
  Mitigations       : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host              : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted)
  Report            : Schema 1.4.0 │ Suite revision 9 │ Clocksource tsc
  Virt stack        : Docker (via containerd) │ Hyper-V │ Azure
  Balloon driver    : Yes
  Balloon bytes     : 0 B observed
  KSM scanning      : No
  KSM sharing pages : 0
  Cgroup periods    : N/A (no CPU quota)
  Kernel mitigation : spec_rstack_overflow · Vulnerable: Safe RET, no microcode
  Kernel mitigation : spec_store_bypass · Vulnerable
  Kernel mitigation : spectre_v1 · Mitigation: usercopy/swapgs barriers and __user
                      pointer sanitization
  Kernel mitigation : spectre_v2 · Mitigation: Retpolines; STIBP: disabled; RSB filling;
                      PBRSB-eIBRS: Not affected; BHI: Not affected
  Kernel mitigation : tsa · Vulnerable: No microcode
  Not affected      : 14 entries (full list in JSON)

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                      AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score             : Single-Core 2503.4 │ Multi-Core 8332.2 (4T) [Native Index · AVX2]
                      3.33x scaling
  Sustained         : P50 8321.4 │ P95 floor 8282.8 (0.5% below P50)
  CPU Windows       : Single warm-up 800ms / measured 2.0s
                      Multi warm-up 800ms / measured 2.0s
  CPU build         : opt-level=3 │ SHA-256 sha_ni
  CPU Variance      : Single CV 0.3% / IQR 0.6% / 8 slices
                      Multi CV 0.4% / IQR 0.7% / 8 slices │ Confidence High
  Host steal        : ▁▁▁▁▁▁▁▁ │ Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 8 samples
  Throttling        : cgroup N/A (no CPU quota) │ Idle PSI 0.1% │ SC PSI 0.0%
                      MC PSI 1.9% │ System Mem PSI 0.0% │ Freq drop N/A (not exposed)

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)
  Local stack       : TCP cubic │ qdisc N/A (not exposed) │ MTU eth0 1500
                      IPv4 route available │ IPv6 route N/A (not applicable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [A · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : High-End · [PASS] No instability observed                              │
  │ Advice    : High-concurrency APIs, CI/CD builds, and compute workers               │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed           : Total 6.1s │ Pre 10ms │ CPU 6.1s │ Mem skip │ Disk skip │ Net skip
```

</details>

<details>
<summary>[PASS] ubuntu:26.04 (Ubuntu 26.04.1 LTS) — SC 2505.1 · CPU [A · WARN] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Ubuntu 26.04.1 LTS │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2505 (±0.1%) │ Multi 7063 (4T · 2.82x, ±9.5%) [Native · AVX2]
  Contention  : Active — 15.7% multi-core CPU PSI, 0.2% idle CPU PSI, 0.1% single-core
                CPU PSI, 0.0% host steal

▸ VERDICT
  Scorecard   : CPU [A · WARN]
  Profile     : High-End · [WARN] Active CPU contention (Stability Downgraded)
  Finding     : Active CPU contention (15.7% multi-core CPU PSI)
  Finding     : High measurement variance (±9.5% CV) — noisy host or turbo fluctuation
  Best For    : Fault-tolerant / non-critical batch or background tasks only; avoid
                latency-sensitive databases or low-latency services due to active
                host/storage contention
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] debian:11 (Debian GNU/Linux 11 (bullseye)) — SC 4334.4 · CPU [S · WATCH] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Debian GNU/Linux 11 (bullseye) │ x86_64 │ Docker │ Nitro │ AWS
  CPU         : Intel(R) Xeon(R) 6975P-C (4 vCPU, 2P/4L)
                Single 4334 (±0.1%) │ Multi 11239 (4T · 2.59x) [Native · AVX2]
  Contention  : Elevated — 6.0% multi-core CPU PSI, 0.1% idle CPU PSI, 0.0% single-core
                CPU PSI, 0.0% host steal

▸ VERDICT
  Scorecard   : CPU [S · WATCH]
  Profile     : Flagship · [WATCH] Elevated CPU queue contention
  Finding     : Elevated CPU queue contention (6.0% multi-core CPU PSI)
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
                (review Watch items above before deploying latency-critical
                production workloads)
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] debian:12 (Debian GNU/Linux 12 (bookworm)) — SC 3908.4 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Debian GNU/Linux 12 (bookworm) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3908 (±0.4%) │ Multi 10620 (4T · 2.72x) [Native · AVX2]
  Contention  : None observed (2.9% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] debian:13 (Debian GNU/Linux 13 (trixie)) — SC 3888.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Debian GNU/Linux 13 (trixie) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3889 (±0.6%) │ Multi 10773 (4T · 2.77x) [Native · AVX2]
  Contention  : None observed (1.8% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:8 (Rocky Linux 8.10 (Green Obsidian)) — SC 4623.0 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Rocky Linux 8.10 (Green Obsidian) │ x86_64 │ Docker │ Nitro │ AWS
  CPU         : Intel(R) Xeon(R) 6975P-C (4 vCPU, 2P/4L)
                Single 4623 (±0.1%) │ Multi 11734 (4T · 2.54x) [Native · AVX2]
  Contention  : None observed (1.8% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:9 (Rocky Linux 9.9 (Blue Onyx)) — SC 2538.5 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Rocky Linux 9.9 (Blue Onyx) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2538 (±1.2%) │ Multi 8572 (4T · 3.38x) [Native · AVX2]
  Contention  : None observed (2.0% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [A · PASS]
  Profile     : High-End · [PASS] No instability observed
  Best For    : High-concurrency APIs, CI/CD builds, and compute workers
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:10 (Rocky Linux 10.3 (Red Quartz)) — SC 2860.5 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Rocky Linux 10.3 (Red Quartz) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 2860 (±1.8%) │ Multi 8313 (4T · 2.91x) [Native · AVX2]
  Contention  : None observed (1.8% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [A · PASS]
  Profile     : High-End · [PASS] No instability observed
  Best For    : High-concurrency APIs, CI/CD builds, and compute workers
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] almalinux:8 (AlmaLinux 8.10 (Cerulean Leopard)) — SC 3788.6 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : AlmaLinux 8.10 (Cerulean Leopard) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3789 (±0.2%) │ Multi 10735 (4T · 2.83x) [Native · AVX2]
  Contention  : None observed (2.1% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] almalinux:9 (AlmaLinux 9.9 (Chartreuse Bobcat)) — SC 2523.2 · CPU [A · WATCH] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : AlmaLinux 9.9 (Chartreuse Bobcat) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2523 (±0.4%) │ Multi 8388 (4T · 3.32x) [Native · AVX2]
  Contention  : Elevated — 6.0% multi-core CPU PSI, 0.1% idle CPU PSI, 0.0% single-core
                CPU PSI, 0.0% host steal

▸ VERDICT
  Scorecard   : CPU [A · WATCH]
  Profile     : High-End · [WATCH] Elevated CPU queue contention
  Finding     : Elevated CPU queue contention (6.0% multi-core CPU PSI)
  Best For    : High-concurrency APIs, CI/CD builds, and compute workers (review Watch
                items above before deploying latency-critical production workloads)
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] almalinux:10 (AlmaLinux 10.3 (Mauve Lion)) — SC 2542.6 · CPU [A · WATCH] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : AlmaLinux 10.3 (Mauve Lion) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2543 (±0.1%) │ Multi 7718 (4T · 3.04x, ±10.3%) [Native · AVX2]
  Contention  : Elevated — 12.5% multi-core CPU PSI, 0.2% idle CPU PSI, 0.1% single-core
                CPU PSI, 0.0% host steal

▸ VERDICT
  Scorecard   : CPU [A · WATCH]
  Profile     : High-End · [WATCH] Elevated CPU queue contention
  Finding     : Elevated CPU queue contention (12.5% multi-core CPU PSI)
  Finding     : High measurement variance (±10.3% CV) — noisy host or turbo fluctuation
  Best For    : High-concurrency APIs, CI/CD builds, and compute workers (review Watch
                items above before deploying latency-critical production workloads)
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] quay.io/centos/centos:stream9 (CentOS Stream 9) — SC 4807.0 · CPU [S+ · PASS] · Apex (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : CentOS Stream 9 │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V45 96-Core Processor (4 vCPU, 2P/4L)
                Single 4807 (±0.6%) │ Multi 12310 (4T · 2.56x) [Native · AVX2]
  Contention  : None observed (2.0% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S+ · PASS]
  Profile     : Apex · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] oraclelinux:9 (Oracle Linux Server 9.9) — SC 3894.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Oracle Linux Server 9.9 │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3895 (±0.7%) │ Multi 10686 (4T · 2.74x) [Native · AVX2]
  Contention  : None observed (1.7% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] amazonlinux:2023 (Amazon Linux 2023.12.20261127) — SC 2789.0 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Amazon Linux 2023.12.20261127 │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 2789 (±0.2%) │ Multi 8217 (4T · 2.95x) [Native · AVX2]
  Contention  : None observed (1.7% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [A · PASS]
  Profile     : High-End · [PASS] No instability observed
  Best For    : High-concurrency APIs, CI/CD builds, and compute workers
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] fedora:latest (Fedora Linux 45 (Container Image)) — SC 3765.2 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Fedora Linux 45 (Container Image) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3765 (±0.3%) │ Multi 10769 (4T · 2.86x) [Native · AVX2]
  Contention  : None observed (1.9% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] opensuse/leap:latest (openSUSE Leap 16.1) — SC 4605.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : openSUSE Leap 16.1 │ x86_64 │ Docker │ Nitro │ AWS
  CPU         : Intel(R) Xeon(R) 6975P-C (4 vCPU, 2P/4L)
                Single 4606 (±0.2%) │ Multi 11784 (4T · 2.56x) [Native · AVX2]
  Contention  : None observed (1.4% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] alpine:latest (Alpine Linux v3.25) — SC 4625.1 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Alpine Linux v3.25 │ x86_64 │ Docker │ Nitro │ AWS
  CPU         : Intel(R) Xeon(R) 6975P-C (4 vCPU, 2P/4L)
                Single 4625 (±0.3%) │ Multi 10891 (4T · 2.35x) [Native · AVX2]
  Contention  : None observed (1.5% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] archlinux:latest (Arch Linux) — SC 4712.3 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.2 [CPU-Only] · Performance Instrument            2026-12-09 16:59 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Arch Linux │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V45 96-Core Processor (4 vCPU, 2P/4L)
                Single 4712 (±5.0%) │ Multi 13285 (4T · 2.82x) [Native · AVX2]
  Contention  : None observed (1.8% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>
