# YABS-NG v0.7.3 CI Distro Matrix Summary

**Version:** `v0.7.3` · **Ref:** `main` · **Commit:** `84f30f0` · **Date (UTC):** `2026-12-07 03:18 UTC` · **Passed:** `19/19` · **Workflow:** [GitHub Actions Run](https://github.com/Helloyryr/yabs-ng/actions/runs/47740990008)

| Status | Image | Pkg | Detected Distro | CPU Model | SC | MC | Steal | CPU PSI | Freq Drop | Verdict |
| :---: | :--- | :---: | :--- | :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| PASS | `ubuntu:22.04` | `deb` | Ubuntu 22.04.5 LTS | INTEL(R) XEON(R) PLATINUM 8573C | 3678.2 | 8785.2 (3T) | 0.0% | 0.3% | 0.1% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `ubuntu:24.04` | `deb` | Ubuntu 24.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2548.5 | 7062.4 (3T) | 0.0% | 0.4% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `ubuntu:26.04` | `deb` | Ubuntu 26.04.1 LTS | AMD EPYC 9V45 96-Core Processor | 5066.2 | 11547.4 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:11` | `deb` | Debian GNU/Linux 11 (bullseye) | AMD EPYC 7763 64-Core Processor | 2519.9 | 6440.4 (3T) | 0.0% | 1.6% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:12` | `deb` | Debian GNU/Linux 12 (bookworm) | AMD EPYC 7763 64-Core Processor | 2573.9 | 6753.0 (3T) | 0.0% | 0.3% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:13` | `deb` | Debian GNU/Linux 13 (trixie) | AMD EPYC 9V74 80-Core Processor | 3855.0 | 9197.5 (3T) | 0.0% | 1.0% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:8` | `rpm` | Rocky Linux 8.10 (Green Obsidian) | AMD EPYC 9V74 80-Core Processor | 3713.8 | 9097.7 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:9` | `rpm` | Rocky Linux 9.9 (Blue Onyx) | AMD EPYC 7763 64-Core Processor | 2507.1 | 7045.3 (3T) | 0.0% | 0.0% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:10` | `rpm` | Rocky Linux 10.3 (Red Quartz) | INTEL(R) XEON(R) PLATINUM 8573C | 4288.2 | 10134.0 (3T) | 0.0% | 0.3% | 19.4% | CPU [S · WATCH] · Flagship (CPU-Only) |
| PASS | `almalinux:8` | `rpm` | AlmaLinux 8.10 (Cerulean Leopard) | AMD EPYC 7763 64-Core Processor | 2553.8 | 6796.5 (3T) | 0.0% | 0.5% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:9` | `rpm` | AlmaLinux 9.9 (Chartreuse Bobcat) | AMD EPYC 9V74 80-Core Processor | 3782.4 | 9200.6 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:10` | `rpm` | AlmaLinux 10.3 (Mauve Lion) | Intel(R) Xeon(R) 6975P-C | 4626.8 | 10498.4 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `quay.io/centos/centos:stream9` | `rpm` | CentOS Stream 9 | AMD EPYC 9V74 80-Core Processor | 3803.3 | 9077.4 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `oraclelinux:9` | `rpm` | Oracle Linux Server 9.9 | INTEL(R) XEON(R) PLATINUM 8573C | 3661.1 | 8636.0 (3T) | 0.0% | 0.3% | 20.0% | CPU [S · WATCH] · Flagship (CPU-Only) |
| PASS | `amazonlinux:2023` | `rpm` | Amazon Linux 2023.12.20261127 | AMD EPYC 9V45 96-Core Processor | 4949.9 | 11481.7 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `fedora:latest` | `rpm` | Fedora Linux 45 (Container Image) | AMD EPYC 9V45 96-Core Processor | 4955.3 | 12120.3 (3T) | 0.0% | 0.4% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `opensuse/leap:latest` | `rpm` | openSUSE Leap 16.1 | AMD EPYC 7763 64-Core Processor | 2566.9 | 6771.0 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `alpine:latest` | `apk` | Alpine Linux v3.25 | AMD EPYC 9V74 80-Core Processor | 3665.8 | 9051.5 (3T) | 0.0% | 0.7% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `archlinux:latest` | `arch` | Arch Linux | AMD EPYC 9V74 80-Core Processor | 3613.1 | 9096.3 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |

## Detailed Terminal Outputs

<details>
<summary>[PASS] ubuntu:22.04 (Ubuntu 22.04.5 LTS) — SC 3678.2 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0462%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 22.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [retbleed, spec_store_bypass, tsx_async_abort]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : INTEL(R) XEON(R) PLATINUM 8573C (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3678.2 │ Multi-Core 8785.2 (3T) [Native Index]
  Sustained     : P50 8770.3 │ P95-Floor 8770.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 0.1%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] ubuntu:24.04 (Ubuntu 24.04.5 LTS) — SC 2548.5 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0366%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 24.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.64 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2548.5 │ Multi-Core 7062.4 (3T) [Native Index]
  Sustained     : P50 7045.3 │ P95-Floor 7045.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.4% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.8s │ Pre 2ms │ CPU 4.8s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] ubuntu:26.04 (Ubuntu 26.04.1 LTS) — SC 5066.2 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0458%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 26.04.1 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 5066.2 │ Multi-Core 11547.4 (3T) [Native Index]
  Sustained     : P50 11422.3 │ P95-Floor 11422.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.2% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:11 (Debian GNU/Linux 11 (bullseye)) — SC 2519.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0445%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 11 (bullseye)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2519.9 │ Multi-Core 6440.4 (3T) [Native Index]
  Sustained     : P50 6433.7 │ P95-Floor 6433.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 1.6% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:12 (Debian GNU/Linux 12 (bookworm)) — SC 2573.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0356%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 12 (bookworm)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2573.9 │ Multi-Core 6753.0 (3T) [Native Index]
  Sustained     : P50 6723.0 │ P95-Floor 6723.0
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:13 (Debian GNU/Linux 13 (trixie)) — SC 3855.0 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0538%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 13 (trixie)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.73 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3855.0 │ Multi-Core 9197.5 (3T) [Native Index]
  Sustained     : P50 9173.0 │ P95-Floor 9173.0
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 1.0% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:8 (Rocky Linux 8.10 (Green Obsidian)) — SC 3713.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0397%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 8.10 (Green Obsidian)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.75 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3713.8 │ Multi-Core 9097.7 (3T) [Native Index]
  Sustained     : P50 9088.3 │ P95-Floor 9088.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.2% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.8s │ Pre 2ms │ CPU 4.8s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:9 (Rocky Linux 9.9 (Blue Onyx)) — SC 2507.1 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0400%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 9.9 (Blue Onyx)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2507.1 │ Multi-Core 7045.3 (3T) [Native Index]
  Sustained     : P50 7043.3 │ P95-Floor 7043.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.0% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:10 (Rocky Linux 10.3 (Red Quartz)) — SC 4288.2 · CPU [S · WATCH] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0280%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 10.3 (Red Quartz)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 2 vuln [retbleed, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : INTEL(R) XEON(R) PLATINUM 8573C (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4288.2 │ Multi-Core 10134.0 (3T) [Native Index]
  Sustained     : P50 10113.3 │ P95-Floor 10113.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 19.4%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · WATCH] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
  │ PROFILE   : Flagship (CPU-Only) · [WATCH] Usable with Caveats                      │
  │ Watch 1   : CPU frequency ran 19.4% below peak without throughput decay (all-core  │
  │             turbo or power cap)                                                    │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped; review Watch items above before deploying        │
  │             latency-critical production workloads)                                 │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:8 (AlmaLinux 8.10 (Cerulean Leopard)) — SC 2553.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0457%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 8.10 (Cerulean Leopard)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2553.8 │ Multi-Core 6796.5 (3T) [Native Index]
  Sustained     : P50 6778.3 │ P95-Floor 6778.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.5% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.8s │ Pre 2ms │ CPU 4.8s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:9 (AlmaLinux 9.9 (Chartreuse Bobcat)) — SC 3782.4 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0415%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 9.9 (Chartreuse Bobcat)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.68 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3782.4 │ Multi-Core 9200.6 (3T) [Native Index]
  Sustained     : P50 9186.7 │ P95-Floor 9186.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:10 (AlmaLinux 10.3 (Mauve Lion)) — SC 4626.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0305%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ AlmaLinux 10.3 (Mauve Lion)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.51 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4626.8 │ Multi-Core 10498.4 (3T) [Native Index]
  Sustained     : P50 10497.3 │ P95-Floor 10497.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 1ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] quay.io/centos/centos:stream9 (CentOS Stream 9) — SC 3803.3 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0483%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ CentOS Stream 9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.74 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3803.3 │ Multi-Core 9077.4 (3T) [Native Index]
  Sustained     : P50 9078.7 │ P95-Floor 9078.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.2% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.8s │ Pre 2ms │ CPU 4.8s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] oraclelinux:9 (Oracle Linux Server 9.9) — SC 3661.1 · CPU [S · WATCH] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0408%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Oracle Linux Server 9.9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.66 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [retbleed, spec_store_bypass, tsx_async_abort]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : INTEL(R) XEON(R) PLATINUM 8573C (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3661.1 │ Multi-Core 8636.0 (3T) [Native Index]
  Sustained     : P50 8634.3 │ P95-Floor 8634.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 20.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · WATCH] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
  │ PROFILE   : Flagship (CPU-Only) · [WATCH] Usable with Caveats                      │
  │ Watch 1   : CPU frequency ran 20.0% below peak without throughput decay (all-core  │
  │             turbo or power cap)                                                    │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped; review Watch items above before deploying        │
  │             latency-critical production workloads)                                 │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] amazonlinux:2023 (Amazon Linux 2023.12.20261127) — SC 4949.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0227%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Amazon Linux 2023.12.20261127
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.66 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4949.9 │ Multi-Core 11481.7 (3T) [Native Index]
  Sustained     : P50 11171.7 │ P95-Floor 11171.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.8s │ Pre 1ms │ CPU 4.8s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] fedora:latest (Fedora Linux 45 (Container Image)) — SC 4955.3 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0272%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Fedora Linux 45 (Container Image)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4955.3 │ Multi-Core 12120.3 (3T) [Native Index]
  Sustained     : P50 12033.0 │ P95-Floor 12033.0
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.4% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] opensuse/leap:latest (openSUSE Leap 16.1) — SC 2566.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0344%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ openSUSE Leap 16.1
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.74 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2566.9 │ Multi-Core 6771.0 (3T) [Native Index]
  Sustained     : P50 6768.0 │ P95-Floor 6768.0
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.2% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] alpine:latest (Alpine Linux v3.25) — SC 3665.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:17 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0640%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Alpine Linux v3.25
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.67 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3665.8 │ Multi-Core 9051.5 (3T) [Native Index]
  Sustained     : P50 9017.7 │ P95-Floor 9017.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.7% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] archlinux:latest (Arch Linux) — SC 3613.1 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0439%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Arch Linux
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3613.1 │ Multi-Core 9096.3 (3T) [Native Index]
  Sustained     : P50 9094.0 │ P95-Floor 9094.0
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped)                                                  │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>
