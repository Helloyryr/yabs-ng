# YABS-NG v0.7.3 CI Distro Matrix Summary

**Version:** `v0.7.3` · **Ref:** `main` · **Commit:** `6eca246` · **Date (UTC):** `2026-12-07 09:22 UTC` · **Passed:** `19/19` · **Workflow:** [GitHub Actions Run](https://github.com/Helloyryr/yabs-ng/actions/runs/47788650982)

| Status | Image | Pkg | Detected Distro | CPU Model | SC | MC | Steal | CPU PSI | Freq Drop | Verdict |
| :---: | :--- | :---: | :--- | :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| PASS | `ubuntu:22.04` | `deb` | Ubuntu 22.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2539.8 | 6731.7 (3T) | 0.0% | 1.3% | 0.0% | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `ubuntu:24.04` | `deb` | Ubuntu 24.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2555.3 | 6836.9 (3T) | 0.0% | 0.2% | 0.0% | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `ubuntu:26.04` | `deb` | Ubuntu 26.04.1 LTS | Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz | 3968.3 | 7369.7 (3T) | 0.0% | 0.0% | 0.3% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:11` | `deb` | Debian GNU/Linux 11 (bullseye) | Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz | 3861.6 | 7433.6 (3T) | 0.0% | 0.1% | 0.1% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `debian:12` | `deb` | Debian GNU/Linux 12 (bookworm) | AMD EPYC 7763 64-Core Processor | 2475.4 | 6821.0 (3T) | 0.0% | 0.2% | 0.0% | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `debian:13` | `deb` | Debian GNU/Linux 13 (trixie) | AMD EPYC 9V74 80-Core Processor | 3737.7 | 9080.4 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:8` | `rpm` | Rocky Linux 8.10 (Green Obsidian) | AMD EPYC 9V45 96-Core Processor | 5012.1 | 11639.6 (3T) | 0.0% | 0.2% | 0.0% | CPU [SPlus · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:9` | `rpm` | Rocky Linux 9.9 (Blue Onyx) | AMD EPYC 9V45 96-Core Processor | 4949.2 | 11892.6 (3T) | 0.0% | 0.1% | 0.0% | CPU [SPlus · PASS] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:10` | `rpm` | Rocky Linux 10.3 (Red Quartz) | AMD EPYC 9V74 80-Core Processor | 3642.4 | 9244.4 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:8` | `rpm` | AlmaLinux 8.10 (Cerulean Leopard) | AMD EPYC 9V45 96-Core Processor | 4874.2 | 10967.0 (3T) | 0.0% | 0.1% | 0.0% | CPU [SPlus · PASS] · Flagship (CPU-Only) |
| PASS | `almalinux:9` | `rpm` | AlmaLinux 9.9 (Chartreuse Bobcat) | AMD EPYC 7763 64-Core Processor | 2532.2 | 6720.1 (3T) | 0.0% | 0.0% | 0.0% | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `almalinux:10` | `rpm` | AlmaLinux 10.3 (Mauve Lion) | AMD EPYC 7763 64-Core Processor | 2570.6 | 6815.0 (3T) | 0.0% | 0.6% | 0.0% | CPU [A · PASS] · High-End (CPU-Only) |
| PASS | `quay.io/centos/centos:stream9` | `rpm` | CentOS Stream 9 | AMD EPYC 9V45 96-Core Processor | 5007.8 | 11997.0 (3T) | 0.0% | 0.2% | 0.0% | CPU [SPlus · PASS] · Flagship (CPU-Only) |
| PASS | `oraclelinux:9` | `rpm` | Oracle Linux Server 9.9 | AMD EPYC 9V74 80-Core Processor | 3836.7 | 9045.0 (3T) | 0.0% | 0.3% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `amazonlinux:2023` | `rpm` | Amazon Linux 2023.12.20261127 | AMD EPYC 9V45 96-Core Processor | 4721.2 | 11187.8 (3T) | 0.0% | 0.4% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `fedora:latest` | `rpm` | Fedora Linux 45 (Container Image) | AMD EPYC 9V74 80-Core Processor | 3743.6 | 9288.5 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `opensuse/leap:latest` | `rpm` | openSUSE Leap 16.1 | AMD EPYC 9V45 96-Core Processor | 5659.1 | 11270.0 (3T) | 0.0% | 0.3% | 0.0% | CPU [SPlus · PASS] · Flagship (CPU-Only) |
| PASS | `alpine:latest` | `apk` | Alpine Linux v3.25 | AMD EPYC 9V74 80-Core Processor | 3947.1 | 9197.0 (3T) | 0.0% | 0.5% | 0.0% | CPU [S · PASS] · Flagship (CPU-Only) |
| PASS | `archlinux:latest` | `arch` | Arch Linux | Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz | 3938.7 | 7352.0 (3T) | 0.0% | 0.3% | 0.1% | CPU [S · PASS] · Flagship (CPU-Only) |

## Detailed Terminal Outputs

<details>
<summary>[PASS] ubuntu:22.04 (Ubuntu 22.04.5 LTS) — SC 2539.8 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0391%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 22.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2539.8 │ Multi-Core 6731.7 (3T) [Native Index · AVX2]
  Short Burst   : P50 6630.3 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 1.3% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [A · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : High-End (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : High-concurrency APIs, CI/CD builds, and compute workers (memory/disk  │
  │             skipped)                                                               │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] ubuntu:24.04 (Ubuntu 24.04.5 LTS) — SC 2555.3 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0373%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 24.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2555.3 │ Multi-Core 6836.9 (3T) [Native Index · AVX2]
  Short Burst   : P50 6825.0 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.2% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [A · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : High-End (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : High-concurrency APIs, CI/CD builds, and compute workers (memory/disk  │
  │             skipped)                                                               │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] ubuntu:26.04 (Ubuntu 26.04.1 LTS) — SC 3968.3 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0545%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 26.04.1 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.70 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [mmio_stale_data, retbleed, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3968.3 │ Multi-Core 7369.7 (3T) [Native Index · AVX2]
  Short Burst   : P50 7351.7 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.0% │ Mem PSI 0.0% │ Freq drop 0.3%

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
<summary>[PASS] debian:11 (Debian GNU/Linux 11 (bullseye)) — SC 3861.6 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0485%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 11 (bullseye)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [mmio_stale_data, retbleed, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3861.6 │ Multi-Core 7433.6 (3T) [Native Index · AVX2]
  Short Burst   : P50 7430.3 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 0.1%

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
<summary>[PASS] debian:12 (Debian GNU/Linux 12 (bookworm)) — SC 2475.4 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0539%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 12 (bookworm)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.73 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2475.4 │ Multi-Core 6821.0 (3T) [Native Index · AVX2]
  Short Burst   : P50 6820.7 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.2% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [A · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : High-End (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : High-concurrency APIs, CI/CD builds, and compute workers (memory/disk  │
  │             skipped)                                                               │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:13 (Debian GNU/Linux 13 (trixie)) — SC 3737.7 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0406%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 13 (trixie)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3737.7 │ Multi-Core 9080.4 (3T) [Native Index · AVX2]
  Short Burst   : P50 9075.7 │ P95-Floor N/A (<5s window)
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
<summary>[PASS] rockylinux/rockylinux:8 (Rocky Linux 8.10 (Green Obsidian)) — SC 5012.1 · CPU [SPlus · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0366%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 8.10 (Green Obsidian)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.68 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 5012.1 │ Multi-Core 11639.6 (3T) [Native Index · AVX2]
  Short Burst   : P50 11624.0 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.2% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S+ · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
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
<summary>[PASS] rockylinux/rockylinux:9 (Rocky Linux 9.9 (Blue Onyx)) — SC 4949.2 · CPU [SPlus · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0289%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 9.9 (Blue Onyx)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.75 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4949.2 │ Multi-Core 11892.6 (3T) [Native Index · AVX2]
  Short Burst   : P50 11805.3 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S+ · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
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
<summary>[PASS] rockylinux/rockylinux:10 (Rocky Linux 10.3 (Red Quartz)) — SC 3642.4 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0498%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 10.3 (Red Quartz)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3642.4 │ Multi-Core 9244.4 (3T) [Native Index · AVX2]
  Short Burst   : P50 9234.3 │ P95-Floor N/A (<5s window)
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
<summary>[PASS] almalinux:8 (AlmaLinux 8.10 (Cerulean Leopard)) — SC 4874.2 · CPU [SPlus · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0316%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 8.10 (Cerulean Leopard)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.75 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4874.2 │ Multi-Core 10967.0 (3T) [Native Index · AVX2]
  Short Burst   : P50 10939.0 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S+ · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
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
<summary>[PASS] almalinux:9 (AlmaLinux 9.9 (Chartreuse Bobcat)) — SC 2532.2 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0357%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 9.9 (Chartreuse Bobcat)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2532.2 │ Multi-Core 6720.1 (3T) [Native Index · AVX2]
  Short Burst   : P50 6716.3 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.0% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [A · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : High-End (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : High-concurrency APIs, CI/CD builds, and compute workers (memory/disk  │
  │             skipped)                                                               │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:10 (AlmaLinux 10.3 (Mauve Lion)) — SC 2570.6 · CPU [A · PASS] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0378%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 10.3 (Mauve Lion)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.64 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2570.6 │ Multi-Core 6815.0 (3T) [Native Index · AVX2]
  Short Burst   : P50 6790.0 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.6% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [A · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : High-End (CPU-Only) · [PASS] Stable Performance                        │
  │ Advice    : High-concurrency APIs, CI/CD builds, and compute workers (memory/disk  │
  │             skipped)                                                               │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] quay.io/centos/centos:stream9 (CentOS Stream 9) — SC 5007.8 · CPU [SPlus · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0286%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ CentOS Stream 9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 5007.8 │ Multi-Core 11997.0 (3T) [Native Index · AVX2]
  Short Burst   : P50 11908.0 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.2% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S+ · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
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
<summary>[PASS] oraclelinux:9 (Oracle Linux Server 9.9) — SC 3836.7 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0526%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Oracle Linux Server 9.9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3836.7 │ Multi-Core 9045.0 (3T) [Native Index · AVX2]
  Short Burst   : P50 8987.0 │ P95-Floor N/A (<5s window)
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
<summary>[PASS] amazonlinux:2023 (Amazon Linux 2023.12.20261127) — SC 4721.2 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0457%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Amazon Linux 2023.12.20261127
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.70 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4721.2 │ Multi-Core 11187.8 (3T) [Native Index · AVX2]
  Short Burst   : P50 11043.0 │ P95-Floor N/A (<5s window)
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
<summary>[PASS] fedora:latest (Fedora Linux 45 (Container Image)) — SC 3743.6 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0439%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Fedora Linux 45 (Container Image)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3743.6 │ Multi-Core 9288.5 (3T) [Native Index · AVX2]
  Short Burst   : P50 9276.3 │ P95-Floor N/A (<5s window)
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
<summary>[PASS] opensuse/leap:latest (openSUSE Leap 16.1) — SC 5659.1 · CPU [SPlus · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0251%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ openSUSE Leap 16.1
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.66 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 5659.1 │ Multi-Core 11270.0 (3T) [Native Index · AVX2]
  Short Burst   : P50 11250.0 │ P95-Floor N/A (<5s window)
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S+ · PASS] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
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
<summary>[PASS] alpine:latest (Alpine Linux v3.25) — SC 3947.1 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0358%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Alpine Linux v3.25
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.68 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3947.1 │ Multi-Core 9197.0 (3T) [Native Index · AVX2]
  Short Burst   : P50 9176.3 │ P95-Floor N/A (<5s window)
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
  Elapsed       : Total 4.7s │ Pre 2ms │ CPU 4.7s │ Mem skip │ Disk skip │ Net skip

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] archlinux:latest (Arch Linux) — SC 3938.7 · CPU [S · PASS] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.3 [Custom] · Linux Performance Instrument        2026-12-07 09:22 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 0b765687...dbe3 (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0481%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Arch Linux
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [mmio_stale_data, retbleed, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container [balloon]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3938.7 │ Multi-Core 7352.0 (3T) [Native Index · AVX2]
  Short Burst   : P50 7349.0 │ P95-Floor N/A (<5s window)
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