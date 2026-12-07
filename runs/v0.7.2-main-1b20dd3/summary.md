# YABS-NG v0.7.2 CI Distro Matrix Summary

**Version:** `v0.7.2` · **Ref:** `main` · **Commit:** `1b20dd3` · **Date (UTC):** `2026-12-07 03:04 UTC` · **Passed:** `19/19` · **Workflow:** [GitHub Actions Run](https://github.com/Helloyryr/yabs-ng/actions/runs/47739317863)

| Status | Image | Pkg | Detected Distro | CPU Model | SC | MC | Steal | CPU PSI | Freq Drop | Verdict |
| :---: | :--- | :---: | :--- | :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| PASS | `ubuntu:22.04` | `deb` | Ubuntu 22.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2519.5 | 6761.5 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `ubuntu:24.04` | `deb` | Ubuntu 24.04.5 LTS | AMD EPYC 9V74 80-Core Processor | 3773.1 | 9051.3 (3T) | 0.0% | 0.6% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `ubuntu:26.04` | `deb` | Ubuntu 26.04.1 LTS | AMD EPYC 9V74 80-Core Processor | 3948.7 | 9330.5 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `debian:11` | `deb` | Debian GNU/Linux 11 (bullseye) | INTEL(R) XEON(R) PLATINUM 8573C | 3664.5 | 9095.8 (3T) | 0.0% | 0.1% | 18.5% | CPU [S · Warn] · Flagship (CPU-Only) |
| PASS | `debian:12` | `deb` | Debian GNU/Linux 12 (bookworm) | AMD EPYC 9V74 80-Core Processor | 3798.4 | 9268.1 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `debian:13` | `deb` | Debian GNU/Linux 13 (trixie) | AMD EPYC 7763 64-Core Processor | 2568.9 | 6794.3 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:8` | `rpm` | Rocky Linux 8.10 (Green Obsidian) | AMD EPYC 7763 64-Core Processor | 2449.5 | 6631.2 (3T) | 0.0% | 0.4% | 0.0% | CPU [A · Pass] · High-End (CPU-Only) |
| PASS | `rockylinux/rockylinux:9` | `rpm` | Rocky Linux 9.9 (Blue Onyx) | AMD EPYC 9V74 80-Core Processor | 3733.6 | 9278.6 (3T) | 0.0% | 0.3% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:10` | `rpm` | Rocky Linux 10.3 (Red Quartz) | AMD EPYC 9V45 96-Core Processor | 4350.3 | 10382.8 (3T) | 0.0% | 0.3% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `almalinux:8` | `rpm` | AlmaLinux 8.10 (Cerulean Leopard) | AMD EPYC 9V45 96-Core Processor | 4978.8 | 11648.7 (3T) | 0.0% | 0.4% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `almalinux:9` | `rpm` | AlmaLinux 9.9 (Chartreuse Bobcat) | AMD EPYC 7763 64-Core Processor | 2496.8 | 6747.9 (3T) | 0.0% | 0.1% | 0.0% | CPU [A · Pass] · High-End (CPU-Only) |
| PASS | `almalinux:10` | `rpm` | AlmaLinux 10.3 (Mauve Lion) | AMD EPYC 7763 64-Core Processor | 2564.9 | 7081.1 (3T) | 0.0% | 0.0% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `quay.io/centos/centos:stream9` | `rpm` | CentOS Stream 9 | AMD EPYC 9V74 80-Core Processor | 4010.2 | 9291.4 (3T) | 0.0% | 24.1% | 0.0% | CPU [S · Watch] · Flagship (CPU-Only) |
| PASS | `oraclelinux:9` | `rpm` | Oracle Linux Server 9.9 | AMD EPYC 7763 64-Core Processor | 2560.3 | 6855.4 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `amazonlinux:2023` | `rpm` | Amazon Linux 2023.12.20261127 | Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz | 3954.5 | 6987.1 (3T) | 0.0% | 0.0% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `fedora:latest` | `rpm` | Fedora Linux 45 (Container Image) | AMD EPYC 7763 64-Core Processor | 2568.5 | 6824.2 (3T) | 0.0% | 0.5% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `opensuse/leap:latest` | `rpm` | openSUSE Leap 16.1 | AMD EPYC 7763 64-Core Processor | 2556.1 | 6816.8 (3T) | 0.0% | 0.6% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `alpine:latest` | `apk` | Alpine Linux v3.25 | AMD EPYC 7763 64-Core Processor | 2532.0 | 6775.3 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `archlinux:latest` | `arch` | Arch Linux | AMD EPYC 7763 64-Core Processor | 2513.5 | 6637.3 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |

## Detailed Terminal Outputs

<details>
<summary>[PASS] ubuntu:22.04 (Ubuntu 22.04.5 LTS) — SC 2519.5 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0333%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 22.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2519.5 │ Multi-Core 6761.5 (3T) [Native Index]
  Sustained     : P50 6761.3 │ P95-Floor 6761.3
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] ubuntu:24.04 (Ubuntu 24.04.5 LTS) — SC 3773.1 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0374%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 24.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3773.1 │ Multi-Core 9051.3 (3T) [Native Index]
  Sustained     : P50 9007.7 │ P95-Floor 9007.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.6% │ Mem PSI 0.0% │ Freq drop 0.0%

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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] ubuntu:26.04 (Ubuntu 26.04.1 LTS) — SC 3948.7 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0476%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 26.04.1 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3948.7 │ Multi-Core 9330.5 (3T) [Native Index]
  Sustained     : P50 9326.3 │ P95-Floor 9326.3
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:11 (Debian GNU/Linux 11 (bullseye)) — SC 3664.5 · CPU [S · Warn] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0434%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 11 (bullseye)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [retbleed, spec_store_bypass, tsx_async_abort]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : INTEL(R) XEON(R) PLATINUM 8573C (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3664.5 │ Multi-Core 9095.8 (3T) [Native Index]
  Sustained     : P50 9092.7 │ P95-Floor 9092.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 18.5%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · WARN] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [WARN] Contention (Stability Downgraded)         │
  │ Alert 1   : Compute throttling or contention detected (cgroup 0.0%, CPU PSI 0.1%,  │
  │             freq drop 18.5%, decay 0.0%)                                           │
  │ Advice    : Fault-tolerant / non-critical batch or background tasks only; avoid    │
  │             latency-sensitive databases or low-latency services due to active      │
  │             host/storage contention                                                │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:12 (Debian GNU/Linux 12 (bookworm)) — SC 3798.4 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0605%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 12 (bookworm)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3798.4 │ Multi-Core 9268.1 (3T) [Native Index]
  Sustained     : P50 9242.7 │ P95-Floor 9242.7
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:13 (Debian GNU/Linux 13 (trixie)) — SC 2568.9 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0348%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 13 (trixie)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2568.9 │ Multi-Core 6794.3 (3T) [Native Index]
  Sustained     : P50 6793.7 │ P95-Floor 6793.7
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:8 (Rocky Linux 8.10 (Green Obsidian)) — SC 2449.5 · CPU [A · Pass] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0548%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 8.10 (Green Obsidian)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.76 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2449.5 │ Multi-Core 6631.2 (3T) [Native Index]
  Sustained     : P50 6606.0 │ P95-Floor 6606.0
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.4% │ Mem PSI 0.0% │ Freq drop 0.0%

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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:9 (Rocky Linux 9.9 (Blue Onyx)) — SC 3733.6 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0470%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 9.9 (Blue Onyx)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.74 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3733.6 │ Multi-Core 9278.6 (3T) [Native Index]
  Sustained     : P50 9262.3 │ P95-Floor 9262.3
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:10 (Rocky Linux 10.3 (Red Quartz)) — SC 4350.3 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0777%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 10.3 (Red Quartz)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4350.3 │ Multi-Core 10382.8 (3T) [Native Index]
  Sustained     : P50 10321.7 │ P95-Floor 10321.7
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:8 (AlmaLinux 8.10 (Cerulean Leopard)) — SC 4978.8 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0495%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 8.10 (Cerulean Leopard)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4978.8 │ Multi-Core 11648.7 (3T) [Native Index]
  Sustained     : P50 11568.3 │ P95-Floor 11568.3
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:9 (AlmaLinux 9.9 (Chartreuse Bobcat)) — SC 2496.8 · CPU [A · Pass] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0410%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 9.9 (Chartreuse Bobcat)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2496.8 │ Multi-Core 6747.9 (3T) [Native Index]
  Sustained     : P50 6736.7 │ P95-Floor 6736.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.1% │ Mem PSI 0.0% │ Freq drop 0.0%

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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:10 (AlmaLinux 10.3 (Mauve Lion)) — SC 2564.9 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0387%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 10.3 (Mauve Lion)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2564.9 │ Multi-Core 7081.1 (3T) [Native Index]
  Sustained     : P50 7081.0 │ P95-Floor 7081.0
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] quay.io/centos/centos:stream9 (CentOS Stream 9) — SC 4010.2 · CPU [S · Watch] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0377%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ CentOS Stream 9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.75 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4010.2 │ Multi-Core 9291.4 (3T) [Native Index]
  Sustained     : P50 9269.3 │ P95-Floor 9269.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 24.1% │ Mem PSI 0.0% │ Freq drop 0.0%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · WATCH] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                │
  │ PROFILE   : Flagship (CPU-Only) · [WATCH] Usable with Caveats                      │
  │ Watch 1   : Elevated CPU scheduling wait (CPU PSI 24.1%, cgroup 0.0%, decay 0.0%)  │
  │             without confirmed steal/throttling                                     │
  │ Advice    : Large Rust/C++ builds, low-latency compute, and CPU-bound workloads    │
  │             (memory/disk skipped) (review Watch items above before deploying       │
  │             latency-critical production workloads)                                 │
  ╰────────────────────────────────────────────────────────────────────────────────────╯

▸ EXECUTION TIMING
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] oraclelinux:9 (Oracle Linux Server 9.9) — SC 2560.3 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0326%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Oracle Linux Server 9.9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2560.3 │ Multi-Core 6855.4 (3T) [Native Index]
  Sustained     : P50 6853.0 │ P95-Floor 6853.0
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] amazonlinux:2023 (Amazon Linux 2023.12.20261127) — SC 3954.5 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0568%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Amazon Linux 2023.12.20261127
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.70 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 3 vuln [mmio_stale_data, retbleed, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) Platinum 8370C CPU @ 2.80GHz (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3954.5 │ Multi-Core 6987.1 (3T) [Native Index]
  Sustained     : P50 6986.3 │ P95-Floor 6986.3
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] fedora:latest (Fedora Linux 45 (Container Image)) — SC 2568.5 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0341%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Fedora Linux 45 (Container Image)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2568.5 │ Multi-Core 6824.2 (3T) [Native Index]
  Sustained     : P50 6820.3 │ P95-Floor 6820.3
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] opensuse/leap:latest (openSUSE Leap 16.1) — SC 2556.1 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0339%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ openSUSE Leap 16.1
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2556.1 │ Multi-Core 6816.8 (3T) [Native Index]
  Sustained     : P50 6793.7 │ P95-Floor 6793.7
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.6% │ Mem PSI 0.0% │ Freq drop 0.0%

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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] alpine:latest (Alpine Linux v3.25) — SC 2532.0 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0366%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Alpine Linux v3.25
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.77 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2532.0 │ Multi-Core 6775.3 (3T) [Native Index]
  Sustained     : P50 6780.3 │ P95-Floor 6780.3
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] archlinux:latest (Arch Linux) — SC 2513.5 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:04 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0511%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Arch Linux
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.73 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2513.5 │ Multi-Core 6637.3 (3T) [Native Index]
  Sustained     : P50 6634.0 │ P95-Floor 6634.0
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
  Elapsed       : Total 4.7s │ Preflight 2ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>
