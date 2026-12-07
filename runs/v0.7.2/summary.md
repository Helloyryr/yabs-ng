# YABS-NG v0.7.2 CI Distro Matrix Summary

**Version:** `v0.7.2` · **Ref:** `v0.7.2` · **Commit:** `1b20dd3` · **Date (UTC):** `2026-12-07 03:04 UTC` · **Passed:** `19/19` · **Workflow:** [GitHub Actions Run](https://github.com/Helloyryr/yabs-ng/actions/runs/47739326842)

| Status | Image | Pkg | Detected Distro | CPU Model | SC | MC | Steal | CPU PSI | Freq Drop | Verdict |
| :---: | :--- | :---: | :--- | :--- | ---: | ---: | ---: | ---: | ---: | :--- |
| PASS | `ubuntu:22.04` | `deb` | Ubuntu 22.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2552.8 | 6764.4 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `ubuntu:24.04` | `deb` | Ubuntu 24.04.5 LTS | AMD EPYC 7763 64-Core Processor | 2551.2 | 6834.5 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `ubuntu:26.04` | `deb` | Ubuntu 26.04.1 LTS | Intel(R) Xeon(R) 6975P-C | 4616.4 | 10225.1 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `debian:11` | `deb` | Debian GNU/Linux 11 (bullseye) | Intel(R) Xeon(R) 6975P-C | 4629.9 | 10771.6 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `debian:12` | `deb` | Debian GNU/Linux 12 (bookworm) | AMD EPYC 7763 64-Core Processor | 2554.8 | 6788.9 (3T) | 0.0% | 0.9% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `debian:13` | `deb` | Debian GNU/Linux 13 (trixie) | AMD EPYC 9V74 80-Core Processor | 3889.1 | 9079.1 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:8` | `rpm` | Rocky Linux 8.10 (Green Obsidian) | Intel(R) Xeon(R) 6975P-C | 4634.6 | 10486.0 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:9` | `rpm` | Rocky Linux 9.9 (Blue Onyx) | AMD EPYC 7763 64-Core Processor | 2501.2 | 6705.6 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `rockylinux/rockylinux:10` | `rpm` | Rocky Linux 10.3 (Red Quartz) | AMD EPYC 9V45 96-Core Processor | 5036.3 | 11585.0 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `almalinux:8` | `rpm` | AlmaLinux 8.10 (Cerulean Leopard) | Intel(R) Xeon(R) 6975P-C | 4618.4 | 10822.0 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `almalinux:9` | `rpm` | AlmaLinux 9.9 (Chartreuse Bobcat) | Intel(R) Xeon(R) 6975P-C | 4609.6 | 10582.9 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `almalinux:10` | `rpm` | AlmaLinux 10.3 (Mauve Lion) | AMD EPYC 7763 64-Core Processor | 2336.6 | 6805.3 (3T) | 0.0% | 0.1% | 0.0% | CPU [A · Pass] · High-End (CPU-Only) |
| PASS | `quay.io/centos/centos:stream9` | `rpm` | CentOS Stream 9 | INTEL(R) XEON(R) PLATINUM 8573C | 4121.6 | 9646.6 (3T) | 0.0% | 0.3% | 18.2% | CPU [S · Warn] · Flagship (CPU-Only) |
| PASS | `oraclelinux:9` | `rpm` | Oracle Linux Server 9.9 | AMD EPYC 7763 64-Core Processor | 2533.6 | 6788.6 (3T) | 0.0% | 0.6% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `amazonlinux:2023` | `rpm` | Amazon Linux 2023.12.20261127 | AMD EPYC 7763 64-Core Processor | 2594.6 | 6813.5 (3T) | 0.0% | 0.1% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `fedora:latest` | `rpm` | Fedora Linux 45 (Container Image) | AMD EPYC 9V74 80-Core Processor | 3804.5 | 9258.5 (3T) | 0.0% | 0.3% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `opensuse/leap:latest` | `rpm` | openSUSE Leap 16.1 | AMD EPYC 7763 64-Core Processor | 2488.7 | 6628.6 (3T) | 0.0% | 0.1% | 0.0% | CPU [A · Pass] · High-End (CPU-Only) |
| PASS | `alpine:latest` | `apk` | Alpine Linux v3.25 | AMD EPYC 9V74 80-Core Processor | 3739.5 | 9098.7 (3T) | 0.0% | 0.5% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |
| PASS | `archlinux:latest` | `arch` | Arch Linux | AMD EPYC 7763 64-Core Processor | 2525.3 | 6749.5 (3T) | 0.0% | 0.2% | 0.0% | CPU [S · Pass] · Flagship (CPU-Only) |

## Detailed Terminal Outputs

<details>
<summary>[PASS] ubuntu:22.04 (Ubuntu 22.04.5 LTS) — SC 2552.8 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0468%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 22.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2552.8 │ Multi-Core 6764.4 (3T) [Native Index]
  Sustained     : P50 6759.7 │ P95-Floor 6759.7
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
<summary>[PASS] ubuntu:24.04 (Ubuntu 24.04.5 LTS) — SC 2551.2 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0338%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Ubuntu 24.04.5 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2551.2 │ Multi-Core 6834.5 (3T) [Native Index]
  Sustained     : P50 6834.3 │ P95-Floor 6834.3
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
<summary>[PASS] ubuntu:26.04 (Ubuntu 26.04.1 LTS) — SC 4616.4 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0331%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ Ubuntu 26.04.1 LTS
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.49 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4616.4 │ Multi-Core 10225.1 (3T) [Native Index]
  Sustained     : P50 10211.7 │ P95-Floor 10211.7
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
  Elapsed       : Total 4.7s │ Preflight 1ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:11 (Debian GNU/Linux 11 (bullseye)) — SC 4629.9 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0253%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ Debian GNU/Linux 11 (bullseye)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.51 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4629.9 │ Multi-Core 10771.6 (3T) [Native Index]
  Sustained     : P50 10761.7 │ P95-Floor 10761.7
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
  Elapsed       : Total 4.7s │ Preflight 1ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:12 (Debian GNU/Linux 12 (bookworm)) — SC 2554.8 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0450%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 12 (bookworm)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2554.8 │ Multi-Core 6788.9 (3T) [Native Index]
  Sustained     : P50 6768.3 │ P95-Floor 6768.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.9% │ Mem PSI 0.0% │ Freq drop 0.0%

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
  Elapsed       : Total 4.8s │ Preflight 2ms │ CPU 4.8s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] debian:13 (Debian GNU/Linux 13 (trixie)) — SC 3889.1 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0443%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Debian GNU/Linux 13 (trixie)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.69 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3889.1 │ Multi-Core 9079.1 (3T) [Native Index]
  Sustained     : P50 9061.7 │ P95-Floor 9061.7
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
  Elapsed       : Total 4.8s │ Preflight 2ms │ CPU 4.8s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:8 (Rocky Linux 8.10 (Green Obsidian)) — SC 4634.6 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0313%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ Rocky Linux 8.10 (Green Obsidian)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.49 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4634.6 │ Multi-Core 10486.0 (3T) [Native Index]
  Sustained     : P50 10480.3 │ P95-Floor 10480.3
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
  Elapsed       : Total 4.7s │ Preflight 1ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:9 (Rocky Linux 9.9 (Blue Onyx)) — SC 2501.2 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0488%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 9.9 (Blue Onyx)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.71 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2501.2 │ Multi-Core 6705.6 (3T) [Native Index]
  Sustained     : P50 6703.7 │ P95-Floor 6703.7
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
  Elapsed       : Total 4.8s │ Preflight 2ms │ CPU 4.8s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] rockylinux/rockylinux:10 (Rocky Linux 10.3 (Red Quartz)) — SC 5036.3 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0364%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Rocky Linux 10.3 (Red Quartz)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.66 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 2 vuln [spec_rstack_overflow, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V45 96-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 5036.3 │ Multi-Core 11585.0 (3T) [Native Index]
  Sustained     : P50 11511.3 │ P95-Floor 11511.3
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
<summary>[PASS] almalinux:8 (AlmaLinux 8.10 (Cerulean Leopard)) — SC 4618.4 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0244%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ AlmaLinux 8.10 (Cerulean Leopard)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.50 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4618.4 │ Multi-Core 10822.0 (3T) [Native Index]
  Sustained     : P50 10805.3 │ P95-Floor 10805.3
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
  Elapsed       : Total 4.8s │ Preflight 1ms │ CPU 4.8s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:9 (AlmaLinux 9.9 (Chartreuse Bobcat)) — SC 4609.6 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0312%
  Kernel / OS   : 7.0.0-1018-aws (x86_64) │ AlmaLinux 9.9 (Chartreuse Bobcat)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.53 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 3 mitigated, 0 vuln (16 n/a)
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : Intel(R) Xeon(R) 6975P-C (4 logical) │ AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4609.6 │ Multi-Core 10582.9 (3T) [Native Index]
  Sustained     : P50 10578.3 │ P95-Floor 10578.3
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
  Elapsed       : Total 4.7s │ Preflight 1ms │ CPU 4.7s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] almalinux:10 (AlmaLinux 10.3 (Mauve Lion)) — SC 2336.6 · CPU [A · Pass] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0338%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ AlmaLinux 10.3 (Mauve Lion)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.70 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2336.6 │ Multi-Core 6805.3 (3T) [Native Index]
  Sustained     : P50 6805.3 │ P95-Floor 6805.3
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
  Elapsed       : Total 4.8s │ Preflight 2ms │ CPU 4.8s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] quay.io/centos/centos:stream9 (CentOS Stream 9) — SC 4121.6 · CPU [S · Warn] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0283%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ CentOS Stream 9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.73 GiB)
  Governor/NUMA : schedutil │ NUMA [0]
  Mitigations   : 3 mitigated, 2 vuln [retbleed, spec_store_bypass]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : INTEL(R) XEON(R) PLATINUM 8573C (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 4121.6 │ Multi-Core 9646.6 (3T) [Native Index]
  Sustained     : P50 9346.3 │ P95-Floor 9346.3
  %Steal (1Hz)  : ▁▁  Avg 0.0% │ P95 0.0% │ Peak 0.0% │ 0.0% time > 5%
  Throttling    : cgroup 0.0% │ CPU PSI 0.3% │ Mem PSI 0.0% │ Freq drop 18.2%

▸ DISK I/O (skipped by --skip-disk)

▸ NETWORK (Skipped in offline mode; pass --net or --full to enable)

▸ FINAL VERDICT
  ╭────────────────────────────────────────────────────────────────────────────────────╮
  │ SCORECARD : CPU [S · WARN] │ MEM [SKIP] │ DISK [SKIP] │ NET [SKIP]                 │
  │ PROFILE   : Flagship (CPU-Only) · [WARN] Contention (Stability Downgraded)         │
  │ Alert 1   : Compute throttling or contention detected (cgroup 0.0%, CPU PSI 0.3%,  │
  │             freq drop 18.2%, decay 0.0%)                                           │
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
<summary>[PASS] oraclelinux:9 (Oracle Linux Server 9.9) — SC 2533.6 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0375%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Oracle Linux Server 9.9
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.73 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2533.6 │ Multi-Core 6788.6 (3T) [Native Index]
  Sustained     : P50 6777.3 │ P95-Floor 6777.3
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
  Elapsed       : Total 4.8s │ Preflight 2ms │ CPU 4.8s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] amazonlinux:2023 (Amazon Linux 2023.12.20261127) — SC 2594.6 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0341%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Amazon Linux 2023.12.20261127
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2594.6 │ Multi-Core 6813.5 (3T) [Native Index]
  Sustained     : P50 6813.0 │ P95-Floor 6813.0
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
<summary>[PASS] fedora:latest (Fedora Linux 45 (Container Image)) — SC 3804.5 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0397%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Fedora Linux 45 (Container Image)
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3804.5 │ Multi-Core 9258.5 (3T) [Native Index]
  Sustained     : P50 9255.0 │ P95-Floor 9255.0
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
<summary>[PASS] opensuse/leap:latest (openSUSE Leap 16.1) — SC 2488.7 · CPU [A · Pass] · High-End (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0555%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ openSUSE Leap 16.1
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.73 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2488.7 │ Multi-Core 6628.6 (3T) [Native Index]
  Sustained     : P50 6626.0 │ P95-Floor 6626.0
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
<summary>[PASS] alpine:latest (Alpine Linux v3.25) — SC 3739.5 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0498%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Alpine Linux v3.25
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.64 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 9V74 80-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✔
  Score         : Single-Core 3739.5 │ Multi-Core 9098.7 (3T) [Native Index]
  Sustained     : P50 9073.0 │ P95-Floor 9073.0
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
  Elapsed       : Total 4.8s │ Preflight 2ms │ CPU 4.8s │ Mem skipped │ Disk skipped
                  Net skipped

▸ ARTIFACTS GENERATED
  • JSON Provenance : /out/report.json
```

</details>

<details>
<summary>[PASS] archlinux:latest (Arch Linux) — SC 2525.3 · CPU [S · Pass] · Flagship (CPU-Only)</summary>

```text
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v0.7.2 [Custom] · Linux Performance Instrument        2026-12-07 03:03 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted   │ Seed: 0x59414253            │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ MEASUREMENT ENVELOPE (Reproducibility Proof)
  Binary SHA256 : 088570f3...572b (Runtime Self-Hashed)
  Isolation     : StrictPinned (Harness CPU 3, Workload 3 cores) │ Overhead: 0.0550%
  Kernel / OS   : 7.0.0-1020-azure (x86_64) │ Arch Linux
  Cgroup Quota  : CPU unlimited (cpuset 0-3) │ Mem unlimited (Avail 14.72 GiB)
  Governor/NUMA : unknown │ NUMA [0]
  Mitigations   : 2 mitigated, 3 vuln [spec_rstack_overflow, spec_store_bypass, tsa]
  Host / Virt   : [REDACTED_HOST] │ 172.17.0.0/24 (NAT, redacted) │ Container
                  [virtio_balloon active]

▸ CPU BENCHMARK & STABILITY TELEMETRY (4.0s Seeded Deterministic Suite)
  Processor     : AMD EPYC 7763 64-Core Processor (4 logical)
                  AES ✔ · AVX2 ✔ · AVX-512 ✖
  Score         : Single-Core 2525.3 │ Multi-Core 6749.5 (3T) [Native Index]
  Sustained     : P50 6742.0 │ P95-Floor 6742.0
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
