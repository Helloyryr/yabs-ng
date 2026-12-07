# YABS-NG v0.7.3 CI Distro Matrix Summary

**Version:** `v0.7.3` · **Ref:** `v0.7.3` · **Commit:** `84f30f0` · **Date (UTC):** `2026-12-07 03:18 UTC` · **Passed:** `19/19` · **Workflow:** [GitHub Actions Run](https://github.com/Helloyryr/yabs-ng/actions/runs/47740998515)

| Status | Image | Pkg | Detected Distro | CPU Model | SC | MC | Steal | CPU PSI | Freq Drop | Verdict |
| :---: | :--- | :---: | :--- | :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| PASS | `ubuntu:22.04` | `deb` | Ubuntu 22.04.5 LTS | AMD EPYC 9V45 96-Core Processor | 4864.7 | 12069.0 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `ubuntu:24.04` | `deb` | Ubuntu 24.04.5 LTS | INTEL(R) XEON(R) PLATINUM 8573C | 3529.0 | 8627.5 (3T) | 0.0% | 0.3% | 0.6% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `ubuntu:26.04` | `deb` | Ubuntu 26.04.1 LTS | AMD EPYC 7763 64-Core Processor | 2519.8 | 6450.3 (3T) | 0.0% | 1.3% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:11` | `deb` | Debian GNU/Linux 11 (bullseye) | AMD EPYC 9V45 96-Core Processor | 4341.2 | 10319.8 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:12` | `deb` | Debian GNU/Linux 12 (bookworm) | AMD EPYC 9V74 80-Core Processor | 3821.8 | 9284.9 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:13` | `deb` | Debian GNU/Linux 13 (trixie) | AMD EPYC 7763 64-Core Processor | 2500.3 | 6902.1 (3T) | 0.0% | 0.3% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:8` | `rpm` | Rocky Linux 8.10 (Green Obsidian) | AMD EPYC 7763 64-Core Processor | 2724.6 | 6884.9 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:9` | `rpm` | Rocky Linux 9.9 (Blue Onyx) | INTEL(R) XEON(R) PLATINUM 8573C | 3569.7 | 8390.7 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:10` | `rpm` | Rocky Linux 10.3 (Red Quartz) | AMD EPYC 9V45 96-Core Processor | 6078.3 | 12079.7 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:8` | `rpm` | AlmaLinux 8.10 (Cerulean Leopard) | AMD EPYC 7763 64-Core Processor | 2524.9 | 6683.5 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:9` | `rpm` | AlmaLinux 9.9 (Chartreuse Bobcat) | Intel(R) Xeon(R) 6973P-C | 4988.6 | 11582.1 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:10` | `rpm` | AlmaLinux 10.3 (Mauve Lion) | AMD EPYC 9V74 80-Core Processor | 2851.9 | 7068.2 (3T) | 0.0% | 0.3% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `quay.io/centos/centos:stream9` | `rpm` | CentOS Stream 9 | Intel(R) Xeon(R) 6975P-C | 4623.9 | 10475.1 (3T) | 0.0% | 0.5% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `oraclelinux:9` | `rpm` | Oracle Linux Server 9.9 | Intel(R) Xeon(R) 6975P-C | 4621.9 | 10646.1 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `amazonlinux:2023` | `rpm` | Amazon Linux 2023.12.20261127 | INTEL(R) XEON(R) PLATINUM 8573C | 3456.8 | 8731.8 (3T) | 0.0% | 0.3% | 0.9% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `fedora:latest` | `rpm` | Fedora Linux 45 (Container Image) | Intel(R) Xeon(R) 6975P-C | 4632.5 | 10758.7 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `opensuse/leap:latest` | `rpm` | openSUSE Leap 16.1 | AMD EPYC 9V45 96-Core Processor | 4978.9 | 11557.8 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `alpine:latest` | `apk` | Alpine Linux v3.25 | Intel(R) Xeon(R) 6975P-C | 4635.9 | 10290.1 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `archlinux:latest` | `arch` | Arch Linux | Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz | 3960.6 | 7288.5 (3T) | 0.0% | 0.3% | 19.2% | CPU [S · WATCH] · Flagship (CPU-Only) |

## Detailed Terminal Outputs

<details>
<summary>[PASS] ubuntu:22.04 (Ubuntu 22.04.5 LTS) — SC 4864.7 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0505%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 22.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.66 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4864.7 │ Multi-Core 12069.0 (3T) [Native Index]
  Sustained     : P50 12054.3 │ P95-Floor 12054.3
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
<summary>[PASS] ubuntu:24.04 (Ubuntu 24.04.5 LTS) — SC 3529.0 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0467%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 24.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [retbleed, spec_store_bypass, tsx_async_abort]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : INTEL(R) XEON(R) PLATINUM 8573C (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3529.0 │ Multi-Core 8627.5 (3T) [Native Index]
  Sustained     : P50 8594.3 │ P95-Floor 8594.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 0.6%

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
<summary>[PASS] ubuntu:26.04 (Ubuntu 26.04.1 LTS) — SC 2519.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0271%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 26.04.1 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2519.8 │ Multi-Core 6450.3 (3T) [Native Index]
  Sustained     : P50 6238.0 │ P95-Floor 6238.0
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 1.3% │ Mem PSI 0.0% │ Freq drop 0.0%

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
<summary>[PASS] debian:11 (Debian GNU/Linux 11 (bullseye)) — SC 4341.2 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0654%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 11 (bullseye)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.70 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4341.2 │ Multi-Core 10319.8 (3T) [Native Index]
  Sustained     : P50 10293.7 │ P95-Floor 10293.7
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
  Elapsed       : Total 4.8s │ Pre 2ms │ CPU 4.8s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:12 (Debian GNU/Linux 12 (bookworm)) — SC 3821.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0447%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 12 (bookworm)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.70 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3821.8 │ Multi-Core 9284.9 (3T) [Native Index]
  Sustained     : P50 9277.0 │ P95-Floor 9277.0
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
<summary>[PASS] debian:13 (Debian GNU/Linux 13 (trixie)) — SC 2500.3 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0365%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 13 (trixie)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.73 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2500.3 │ Multi-Core 6902.1 (3T) [Native Index]
  Sustained     : P50 6895.0 │ P95-Floor 6895.0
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
<summary>[PASS] rockylinux/rockylinux:8 (Rocky Linux 8.10 (Green Obsidian)) — SC 2724.6 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0396%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 8.10 (Green Obsidian)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2724.6 │ Multi-Core 6884.9 (3T) [Native Index]
  Sustained     : P50 6881.3 │ P95-Floor 6881.3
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
<summary>[PASS] rockylinux/rockylinux:9 (Rocky Linux 9.9 (Blue Onyx)) — SC 3569.7 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0424%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 9.9 (Blue Onyx)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.67 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [retbleed, spec_store_bypass, tsx_async_abort]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : INTEL(R) XEON(R) PLATINUM 8573C (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3569.7 │ Multi-Core 8390.7 (3T) [Native Index]
  Sustained     : P50 8386.7 │ P95-Floor 8386.7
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
<summary>[PASS] rockylinux/rockylinux:10 (Rocky Linux 10.3 (Red Quartz)) — SC 6078.3 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0230%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 10.3 (Red Quartz)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.76 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 6078.3 │ Multi-Core 12079.7 (3T) [Native Index]
  Sustained     : P50 12067.3 │ P95-Floor 12067.3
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
<summary>[PASS] almalinux:8 (AlmaLinux 8.10 (Cerulean Leopard)) — SC 2524.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0367%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 8.10 (Cerulean Leopard)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.74 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2524.9 │ Multi-Core 6683.5 (3T) [Native Index]
  Sustained     : P50 6679.3 │ P95-Floor 6679.3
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
  Elapsed       : Total 4.8s │ Pre 2ms │ CPU 4.8s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:9 (AlmaLinux 9.9 (Chartreuse Bobcat)) — SC 4988.6 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0319%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 9.9 (Chartreuse Bobcat)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.73 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 2 vuln [retbleed, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6973P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4988.6 │ Multi-Core 11582.1 (3T) [Native Index]
  Sustained     : P50 11534.0 │ P95-Floor 11534.0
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
<summary>[PASS] almalinux:10 (AlmaLinux 10.3 (Mauve Lion)) — SC 2851.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0517%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 10.3 (Mauve Lion)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.75 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2851.9 │ Multi-Core 7068.2 (3T) [Native Index]
  Sustained     : P50 7063.0 │ P95-Floor 7063.0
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
  Elapsed       : Total 4.8s │ Pre 3ms │ CPU 4.8s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] quay.io/centos/centos:stream9 (CentOS Stream 9) — SC 4623.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0255%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ CentOS Stream 9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.50 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4623.9 │ Multi-Core 10475.1 (3T) [Native Index]
  Sustained     : P50 10460.0 │ P95-Floor 10460.0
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
  Elapsed       : Total 4.7s │ Pre 1ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] oraclelinux:9 (Oracle Linux Server 9.9) — SC 4621.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0376%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ Oracle Linux Server 9.9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.50 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4621.9 │ Multi-Core 10646.1 (3T) [Native Index]
  Sustained     : P50 10630.7 │ P95-Floor 10630.7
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
<summary>[PASS] amazonlinux:2023 (Amazon Linux 2023.12.20261127) — SC 3456.8 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0403%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Amazon Linux 2023.12.20261127
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [retbleed, spec_store_bypass, tsx_async_abort]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : INTEL(R) XEON(R) PLATINUM 8573C (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3456.8 │ Multi-Core 8731.8 (3T) [Native Index]
  Sustained     : P50 8731.3 │ P95-Floor 8731.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 0.9%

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
<summary>[PASS] fedora:latest (Fedora Linux 45 (Container Image)) — SC 4632.5 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0277%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ Fedora Linux 45 (Container Image)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.51 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4632.5 │ Multi-Core 10758.7 (3T) [Native Index]
  Sustained     : P50 10732.7 │ P95-Floor 10732.7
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
<summary>[PASS] opensuse/leap:latest (openSUSE Leap 16.1) — SC 4978.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0554%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ openSUSE Leap 16.1
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4978.9 │ Multi-Core 11557.8 (3T) [Native Index]
  Sustained     : P50 11500.3 │ P95-Floor 11500.3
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
<summary>[PASS] alpine:latest (Alpine Linux v3.25) — SC 4635.9 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0350%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ Alpine Linux v3.25
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.49 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4635.9 │ Multi-Core 10290.1 (3T) [Native Index]
  Sustained     : P50 10284.0 │ P95-Floor 10284.0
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
  Elapsed       : Total 4.7s │ Pre 1ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] archlinux:latest (Arch Linux) — SC 3960.6 · CPU [S · WATCH] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 03:18 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : c779d04d...173e (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0485%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Arch Linux
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.67 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [mmio_stale_data, retbleed, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3960.6 │ Multi-Core 7288.5 (3T) [Native Index]
  Sustained     : P50 7275.0 │ P95-Floor 7275.0
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 19.2%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · WATCH] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
  │ PROFILE   : Flagship (CPU-Only) · [WATCH] Usable with Caveats                      │
  │ Watch 1   : CPU frequency ran 19.2% below peak without throughput decay (all-core  │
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
