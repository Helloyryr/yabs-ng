# YABS-NG v0.8.4-dev Distribution Package Smoke Tests

**Version:** `v0.8.4-dev` · **Ref:** `verify/v0.8.4-ci` · **Commit:** `82e8254` · **Date (UTC):** `2026-12-10 09:13 UTC` · **Installation and smoke tests passed:** `19/19` · **Workflow:** [GitHub Actions Run](https://github.com/Helloyryr/yabs-ng/actions/runs/48510864110)

Each container uses the runner kernel and runs a short CPU-only measurement. Scores are observations on the assigned runners.

| Smoke test | Image | Pkg | Detected Distro | CPU Model | Topology | SC | MC | Scaling | SC CV% | Virt Stack | Steal | CPU PSI | Freq Drop | Verdict |
| :---: | :--- | :---: | :--- | :--- | :--- | ---: | ---: | ---: | ---: | :--- | ---: | ---: | ---: | :--- |
| PASS | `ubuntu:22.04` | `deb` | Ubuntu 22.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2P/4L | 2485.2 | 8331.3 (4T) | 3.35x | 0.2% | Docker │ Hyper-V │ Azure | 0.0% | 1.8% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `ubuntu:24.04` | `deb` | Ubuntu 24.04.5 LTS | Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz | 2P/4L | 3944.2 | 6971.9 (4T) | 1.77x | 0.4% | Docker │ Hyper-V │ Azure | 0.0% | 1.5% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `ubuntu:26.04` | `deb` | Ubuntu 26.04.1 LTS | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3002.0 | 8258.1 (4T) | 2.75x | 0.4% | Docker │ Hyper-V │ Azure | 0.0% | 1.6% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `debian:11` | `deb` | Debian GNU/Linux 11 (bullseye) | Intel(R) Xeon(R) 6975P-C | 2P/4L | 4629.8 | 11376.0 (4T) | 2.46x | 0.2% | Docker │ Nitro │ AWS | 0.0% | 5.2% | N/A | CPU [S · WATCH] · Flagship (CPU-Only) |
| PASS | `debian:12` | `deb` | Debian GNU/Linux 12 (bookworm) | AMD EPYC 7763 64-Core Processor | 2P/4L | 2520.0 | 8480.2 (4T) | 3.37x | 0.1% | Docker │ Hyper-V │ Azure | 0.0% | 1.7% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `debian:13` | `deb` | Debian GNU/Linux 13 (trixie) | Intel(R) Xeon(R) 6973P-C | 2P/4L | 4981.6 | 12414.3 (4T) | 2.49x | 5.9% | Docker │ Hyper-V │ Azure | 0.0% | 1.8% | 4.1% | CPU [S+ · PASS] · Apex (CPU-Only) |
| PASS | `rockylinux/rockylinux:8` | `rpm` | Rocky Linux 8.10 (Green Obsidian) | AMD EPYC 7763 64-Core Processor | 2P/4L | 2501.2 | 8278.0 (4T) | 3.31x | 1.3% | Docker │ Hyper-V │ Azure | 0.0% | 4.9% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `rockylinux/rockylinux:9` | `rpm` | Rocky Linux 9.9 (Blue Onyx) | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3694.2 | 10743.4 (4T) | 2.91x | 0.3% | Docker │ Hyper-V │ Azure | 0.0% | 4.2% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:10` | `rpm` | Rocky Linux 10.3 (Red Quartz) | AMD EPYC 7763 64-Core Processor | 2P/4L | 2576.5 | 8370.2 (4T) | 3.25x | 0.2% | Docker │ Hyper-V │ Azure | 0.0% | 2.3% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `almalinux:8` | `rpm` | AlmaLinux 8.10 (Cerulean Leopard) | INTEL(R) XEON(R) PLATINUM 8573C | 2P/4L | 3689.4 | 10172.7 (4T) | 2.76x | 1.6% | Docker │ Hyper-V │ Azure | 0.0% | 1.4% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:9` | `rpm` | AlmaLinux 9.9 (Chartreuse Bobcat) | AMD EPYC 7763 64-Core Processor | 2P/4L | 2535.5 | 8316.0 (4T) | 3.28x | 0.6% | Docker │ Hyper-V │ Azure | 0.0% | 2.3% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `almalinux:10` | `rpm` | AlmaLinux 10.3 (Mauve Lion) | AMD EPYC 7763 64-Core Processor | 2P/4L | 2506.7 | 8298.0 (4T) | 3.31x | 0.5% | Docker │ Hyper-V │ Azure | 0.0% | 1.9% | N/A | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `quay.io/centos/centos:stream9` | `rpm` | CentOS Stream 9 | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3722.0 | 10698.6 (4T) | 2.87x | 0.2% | Docker │ Hyper-V │ Azure | 0.0% | 1.9% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `oraclelinux:9` | `rpm` | Oracle Linux Server 9.9 | AMD EPYC 7763 64-Core Processor | 2P/4L | 2785.1 | 8404.2 (4T) | 3.02x | 0.1% | Docker │ Hyper-V │ Azure | 0.0% | 4.8% | N/A | CPU [A · WATCH] · High-End (CPU-Only) |
| PASS | `amazonlinux:2023` | `rpm` | Amazon Linux 2023.12.20261204 | Intel(R) Xeon(R) 6975P-C | 2P/4L | 4612.8 | 11451.3 (4T) | 2.48x | 0.2% | Docker │ Nitro │ AWS | 0.0% | 1.4% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `fedora:latest` | `rpm` | Fedora Linux 45 (Container Image) | AMD EPYC 9V45 96-Core Processor | 2P/4L | 5691.1 | 12781.1 (4T) | 2.25x | 0.8% | Docker │ Hyper-V │ Azure | 0.0% | 1.7% | N/A | CPU [S+ · PASS] · Apex (CPU-Only) |
| PASS | `opensuse/leap:latest` | `rpm` | openSUSE Leap 16.1 | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3802.4 | 10770.0 (4T) | 2.83x | 0.2% | Docker │ Hyper-V │ Azure | 0.0% | 1.6% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `alpine:latest` | `apk` | Alpine Linux v3.25 | Intel(R) Xeon(R) 6975P-C | 2P/4L | 4610.3 | 12188.7 (4T) | 2.64x | 0.2% | Docker │ Nitro │ AWS | 0.0% | 4.1% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `archlinux:latest` | `arch` | Arch Linux | AMD EPYC 9V74 80-Core Processor | 2P/4L | 3880.8 | 10751.2 (4T) | 2.77x | 1.6% | Docker │ Hyper-V │ Azure | 0.0% | 1.6% | N/A | CPU [S · PASS] · Flagship (CPU-Only) |

## Detailed Terminal Outputs

<details>
<summary>[PASS] ubuntu:22.04 (Ubuntu 22.04.5 LTS) — SC 2485.2 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Ubuntu 22.04.5 LTS │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2485 (±0.2%) │ Multi 8331 (4T · 3.35x) [Native · AVX2]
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
<summary>[PASS] ubuntu:24.04 (Ubuntu 24.04.5 LTS) — SC 3944.2 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Ubuntu 24.04.5 LTS │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (4 vCPU, 2P/4L)
                Single 3944 (±0.4%) │ Multi 6972 (4T · 1.77x) [Native · AVX2]
  Contention  : None observed (1.5% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

Audit view

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [Audit · CPU-Only]                         2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Environment & Provenance)
  Binary SHA256     : f87f896a6da786492d9a8c08a30d8b10ab3beae7b71740d07363b1c307600fdc
  Isolation         : SharedLightweight (Sampler shares CPUs with the workload)
                      Overhead: 0.0310%
  Kernel / OS       : 7.0.0-1024-azure (x86_64) │ Ubuntu 24.04.5 LTS
  Cgroup Quota      : no CPU quota (cpuset 0-3) │ Mem unlimited (Avail 14.70 GiB)
  Governor/NUMA     : schedutil │ NUMA [0]
  Mitigations       : 3 mitigated, 3 vuln [mmio_stale_data, retbleed, spec_store_bypass]
  Host              : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted)
  Report            : Schema 1.4.0 │ Suite revision 9 │ Clocksource tsc
  Virt stack        : Docker (via containerd) │ Hyper-V │ Azure
  Balloon driver    : Yes
  Balloon bytes     : 0 B observed
  KSM scanning      : No
  KSM sharing pages : 0
  Cgroup periods    : N/A (no CPU quota)
  Kernel mitigation : indirect_target_selection · Mitigation: Aligned branch/return
                      thunks
  Kernel mitigation : mmio_stale_data · Vulnerable: Clear CPU buffers attempted, no
                      microcode; SMT Host state unknown
  Kernel mitigation : retbleed · Vulnerable
  Kernel mitigation : spec_store_bypass · Vulnerable
  Kernel mitigation : spectre_v1 · Mitigation: usercopy/swapgs barriers and __user
                      pointer sanitization
  Kernel mitigation : spectre_v2 · Mitigation: Retpolines; STIBP: disabled; RSB filling;
                      PBRSB-eIBRS: Not affected; BHI: Retpoline
  Not affected      : 13 entries (full list in JSON)

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor         : Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (4 vCPU, 2P/4L)
                      AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score             : Single-Core 3944.0 │ Multi-Core 7066.0 (4T) [Native Index · AVX2]
                      1.79x scaling
  Sustained         : P50 7066.0 │ P95 floor 6997.3 (1.0% below P50)
  CPU Windows       : Single warm-up 300ms / measured 2.0s
                      Multi warm-up 300ms / measured 2.0s
  CPU build         : opt-level=3 │ SHA-256 sha_ni
  CPU Variance      : Single CV 1.0% / IQR 0.1% / 8 slices
                      Multi CV 0.4% / IQR 0.3% / 8 slices │ Confidence High
  Host steal        : ▁▁▁▁▁▁▁▁ │ Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 8 samples
  Throttling        : cgroup N/A (no CPU quota) │ Idle PSI 0.1% │ SC PSI 0.0%
                      MC PSI 1.7% │ System Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)
  Local stack       : TCP cubic │ qdisc N/A (not exposed) │ MTU eth0 1500
                      IPv4 route available │ IPv6 route N/A (not applicable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship · [PASS] No instability observed                              │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed           : Total 5.1s │ Pre 10ms │ CPU 5.1s │ Mem skip │ Disk skip │ Net skip
```

</details>

<details>
<summary>[PASS] ubuntu:26.04 (Ubuntu 26.04.1 LTS) — SC 3002.0 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Ubuntu 26.04.1 LTS │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3002 (±0.4%) │ Multi 8258 (4T · 2.75x) [Native · AVX2]
  Contention  : None observed (1.6% CPU PSI · 0.0% host steal)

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
<summary>[PASS] debian:11 (Debian GNU/Linux 11 (bullseye)) — SC 4629.8 · CPU [S · WATCH] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Debian GNU/Linux 11 (bullseye) │ x86_64 │ Docker │ Nitro │ AWS
  CPU         : Intel(R) Xeon(R) 6975P-C (4 vCPU, 2P/4L)
                Single 4630 (±0.2%) │ Multi 11376 (4T · 2.46x) [Native · AVX2]
  Contention  : Elevated — 5.2% multi-core CPU PSI, 0.1% single-core CPU PSI, 0.1% idle
                CPU PSI, 0.0% host steal

▸ VERDICT
  Scorecard   : CPU [S · WATCH]
  Profile     : Flagship · [WATCH] Elevated CPU queue contention
  Finding     : Elevated CPU queue contention (5.2% multi-core CPU PSI)
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
                (review Watch items above before deploying latency-critical
                production workloads)
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] debian:12 (Debian GNU/Linux 12 (bookworm)) — SC 2520.0 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Debian GNU/Linux 12 (bookworm) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2520 (±0.1%) │ Multi 8480 (4T · 3.37x) [Native · AVX2]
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
<summary>[PASS] debian:13 (Debian GNU/Linux 13 (trixie)) — SC 4981.6 · CPU [S+ · PASS] · Apex (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Debian GNU/Linux 13 (trixie) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : Intel(R) Xeon(R) 6973P-C (4 vCPU, 2P/4L)
                Single 4982 (±5.9%) │ Multi 12414 (4T · 2.49x) [Native · AVX2]
  Contention  : None observed (1.8% CPU PSI · 0.0% host steal)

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
<summary>[PASS] rockylinux/rockylinux:8 (Rocky Linux 8.10 (Green Obsidian)) — SC 2501.2 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Rocky Linux 8.10 (Green Obsidian) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2501 (±1.3%) │ Multi 8278 (4T · 3.31x) [Native · AVX2]
  Contention  : None observed (4.9% CPU PSI · 0.0% host steal)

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
<summary>[PASS] rockylinux/rockylinux:9 (Rocky Linux 9.9 (Blue Onyx)) — SC 3694.2 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Rocky Linux 9.9 (Blue Onyx) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3694 (±0.3%) │ Multi 10743 (4T · 2.91x) [Native · AVX2]
  Contention  : None observed (4.2% CPU PSI · 0.0% host steal)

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
<summary>[PASS] rockylinux/rockylinux:10 (Rocky Linux 10.3 (Red Quartz)) — SC 2576.5 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Rocky Linux 10.3 (Red Quartz) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2576 (±0.2%) │ Multi 8370 (4T · 3.25x) [Native · AVX2]
  Contention  : None observed (2.3% CPU PSI · 0.0% host steal)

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
<summary>[PASS] almalinux:8 (AlmaLinux 8.10 (Cerulean Leopard)) — SC 3689.4 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : AlmaLinux 8.10 (Cerulean Leopard) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : INTEL(R) XEON(R) PLATINUM 8573C (4 vCPU, 2P/4L)
                Single 3689 (±1.6%) │ Multi 10173 (4T · 2.76x) [Native · AVX2]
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
<summary>[PASS] almalinux:9 (AlmaLinux 9.9 (Chartreuse Bobcat)) — SC 2535.5 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : AlmaLinux 9.9 (Chartreuse Bobcat) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2536 (±0.6%) │ Multi 8316 (4T · 3.28x) [Native · AVX2]
  Contention  : None observed (2.3% CPU PSI · 0.0% host steal)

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
<summary>[PASS] almalinux:10 (AlmaLinux 10.3 (Mauve Lion)) — SC 2506.7 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : AlmaLinux 10.3 (Mauve Lion) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2507 (±0.5%) │ Multi 8298 (4T · 3.31x) [Native · AVX2]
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
<summary>[PASS] quay.io/centos/centos:stream9 (CentOS Stream 9) — SC 3722.0 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : CentOS Stream 9 │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3722 (±0.2%) │ Multi 10699 (4T · 2.87x) [Native · AVX2]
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
<summary>[PASS] oraclelinux:9 (Oracle Linux Server 9.9) — SC 2785.1 · CPU [A · WATCH] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Oracle Linux Server 9.9 │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 7763 64-Core Processor (4 vCPU, 2P/4L)
                Single 2785 (±0.1%) │ Multi 8404 (4T · 3.02x, ±6.3%) [Native · AVX2]
  Contention  : Jitter observed — ±6.3% CV (4.8% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [A · WATCH]
  Profile     : High-End · [WATCH] Usable with Caveats
  Finding     : High measurement variance (±6.3% CV) — noisy host or turbo fluctuation
  Best For    : High-concurrency APIs, CI/CD builds, and compute workers (review Watch
                items above before deploying latency-critical production workloads)
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>

<details>
<summary>[PASS] amazonlinux:2023 (Amazon Linux 2023.12.20261204) — SC 4612.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Amazon Linux 2023.12.20261204 │ x86_64 │ Docker │ Nitro │ AWS
  CPU         : Intel(R) Xeon(R) 6975P-C (4 vCPU, 2P/4L)
                Single 4613 (±0.2%) │ Multi 11451 (4T · 2.48x) [Native · AVX2]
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
<summary>[PASS] fedora:latest (Fedora Linux 45 (Container Image)) — SC 5691.1 · CPU [S+ · PASS] · Apex (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Fedora Linux 45 (Container Image) │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V45 96-Core Processor (4 vCPU, 2P/4L)
                Single 5691 (±0.8%) │ Multi 12781 (4T · 2.25x) [Native · AVX2]
  Contention  : None observed (1.7% CPU PSI · 0.0% host steal)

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
<summary>[PASS] opensuse/leap:latest (openSUSE Leap 16.1) — SC 3802.4 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : openSUSE Leap 16.1 │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3802 (±0.2%) │ Multi 10770 (4T · 2.83x) [Native · AVX2]
  Contention  : None observed (1.6% CPU PSI · 0.0% host steal)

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
<summary>[PASS] alpine:latest (Alpine Linux v3.25) — SC 4610.3 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Alpine Linux v3.25 │ x86_64 │ Docker │ Nitro │ AWS
  CPU         : Intel(R) Xeon(R) 6975P-C (4 vCPU, 2P/4L)
                Single 4610 (±0.2%) │ Multi 12189 (4T · 2.64x) [Native · AVX2]
  Contention  : None observed (4.1% CPU PSI · 0.0% host steal)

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
<summary>[PASS] archlinux:latest (Arch Linux) — SC 3880.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.8.4-dev [CPU-Only] · Performance Instrument        2026-12-10 09:13 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Arch Linux │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3881 (±1.6%) │ Multi 10751 (4T · 2.77x) [Native · AVX2]
  Contention  : None observed (1.6% CPU PSI · 0.0% host steal)

▸ VERDICT
  Scorecard   : CPU [S · PASS]
  Profile     : Flagship · [PASS] No instability observed
  Best For    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads
  Elapsed     : 5.1s (mem/disk/net skipped)
  Report JSON : /out/report.json
  Tip         : Run with --audit for full telemetry & reproducibility envelope.
```

</details>
