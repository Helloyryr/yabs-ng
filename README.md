# yabs-ng

**Deterministic Linux Performance Instrument — Offline-First, Privacy-by-Design, Single Static Binary.**

`yabs-ng` 是一款用 Rust + `musl` 打造的现代化 Linux 性能与稳定性体检仪器（单静态二进制约 `1.4–1.8 MB`，零运行时依赖）。它在兼容原版 YABS 行业横向标尺（`fio` / `iperf3` / 可选官方 `Geekbench 6/7`）的同时，内置 **1Hz 隔离遥测、动态稳定性降级引擎、内存吞吐与多级缓存延迟、原生 Linux `io_uring` 高队列异步磁盘引擎、默认隐私脱敏与可复现构建校验**，专治廉价/超售云主机“短跑高分、上线卡死”的痛点。

---

## 核心特性

- **双模式分层体验**
  - **快速体检（默认 `--quick`）**：约 `20–30s` 完成、**当前目录零文件残留**（纯终端真彩色输出）。
  - **深度审计（`--full`）**：`30s` 持续 CPU 稳态窗口抓 Burst 积分耗尽与降频、全 5 区域双栈测速，并自动产出离线自包含 `HTML/SVG` 与 `JSON Provenance` 报告。
- **抓出原版测不出来的超售与争抢**：独立线程以 1Hz 采集 `%Steal`、`CPU/Mem/IO PSI`、cgroup v1/v2 限流与主频波动；实时检测高争抢、高抖动、磁盘假死（`I/O Stalled`）及网络严重重传（`Net Congestion`），并动态降级 `VERDICT` 与适用场景建议。
- **内存带宽 + L1/L2/L3/DRAM 延迟**：内置 64B Sattolo 单环 Pointer-Chasing 与预分页多线程顺序读写/拷贝基准，约 1 秒区分老旧 DDR3 与现代 DDR5/高带宽架构。
- **三级不可压缩直写磁盘引擎**：`O_DIRECT` + ChaCha8 不可压缩数据对抗宿主机 ZFS 压缩与 Page Cache 作弊；自动按 `fio (io_uring → libaio → psync)` → **内置零依赖 Linux `io_uring` (QD=64)** → **多线程并发 `O_DIRECT` (QD=8)** 无缝降级。
- **双栈熔断网络测速**：先并发 800ms 双栈（IPv4/IPv6）TCP 健康探测并秒级绕过死节点，再串行跑 `iperf3 -P 8` 双向带宽与双向重传统计。
- **全发行版生产加固兼容**：原生兼容 Ubuntu 22.04–26.04、Debian 11–13、Rocky Linux 8/9/10（支持 `cgroup v1/v2` 回退、`/tmp noexec` & SELinux 自动探测避让、内嵌纯 Rust `tar.gz` 解压，每次发版提供 `.deb` / `.rpm` 与三端静态 ELF）。
- **零信任供应链与默认隐私脱敏**：默认不上传任何主机数据，主机名/IP/UUID/容器 ID 自动脱敏；`run.sh` 强制校验 `SHA256SUMS`，发布产物附带 Sigstore Cosign 无密钥签名并经过 CI 字节级可复现构建门禁。

---

## 快速开始

### 1. 一键零信任运行（POSIX `sh`，无需 `bash`）

```bash
# 快速体检（离线、零落盘、约 20–30s，自适应终端真彩色）
curl -fsSL [https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh](https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh) | sh

# 快速体检 + 3 区域双栈网络实测（EU-West / US-East / AP-East）
curl -fsSL [https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh](https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh) | sh -s -- --net

# 深度审计（30s CPU 稳态 + 全 5 区域测速 + 自动生成 HTML/SVG 与 JSON）
curl -fsSL [https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh](https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh) | sh -s -- --full

# 兼容原版 YABS 标尺：官方 Geekbench 6 + 10s 混合抖动探针 + 1Hz 隔离遥测护航
# 注：日常自用排雷直接跑默认模式（离线约 20–30s，加 --net 约 1 分钟内）即可；
# 仅需横向对齐全网 Geekbench 6 榜单时再加 --gb 6（现代 EPYC/Ryzen 约 2–4 分钟，老旧无 AVX2 低配 CPU 通常需 10–20 分钟）。
curl -fsSL [https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh](https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh) | sh -s -- \
  --gb 6 --upload --net --fetch-tools --allow-unverified-download
```

### 2. 原生包安装（Ubuntu / Debian / Rocky Linux）

前往 GitHub Releases 获取对应架构（`amd64` / `arm64` / `riscv64`）的安装包：

```bash
# Ubuntu 22.04–26.04 / Debian 11–13
curl -fsSLO [https://github.com/Helloyryr/yabs-ng/releases/latest/download/yabs-ng_0.5.1_amd64.deb](https://github.com/Helloyryr/yabs-ng/releases/latest/download/yabs-ng_0.5.1_amd64.deb)
sudo dpkg -i yabs-ng_0.5.1_amd64.deb
yabs-ng run --net

# Rocky Linux 8/9/10 (RHEL 系)
curl -fsSLO [https://github.com/Helloyryr/yabs-ng/releases/latest/download/yabs-ng-0.5.1-1.x86_64.rpm](https://github.com/Helloyryr/yabs-ng/releases/latest/download/yabs-ng-0.5.1-1.x86_64.rpm)
sudo rpm -ivh yabs-ng-0.5.1-1.x86_64.rpm
yabs-ng run --net
```

或使用引导脚本直接安装二进制至 `/usr/local/bin/yabs-ng`：

```bash
curl -fsSL [https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh](https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh) | sh -s -- --install
```

---

## 与原版 YABS 的能力对比

| 维度 | 经典 YABS | `yabs-ng` (v0.5.1) |
| :--- | :--- | :--- |
| **实现形态** | Bash 脚本 + 外部依赖 | 单静态 Rust `musl` 二进制（`1.4–1.8 MB`，提供 `.deb`/`.rpm`） |
| **CPU 与超售审计** | Geekbench 单次短跑 | 内置确定性压测 / 可选官方 Geekbench 6/7 + 全程 1Hz 隔离遥测（`%Steal` / PSI / cgroup / 降频 / Burst 衰减） |
| **内存与缓存层次** | 无 | 内置 Seq Read/Write/Copy 带宽 + L1/L2/L3/DRAM 延迟 |
| **磁盘防作弊与引擎** | `fio`（遇缺或受限即跳过） | ChaCha8 不可压缩直写 + P50/P99 尾延迟 + PSI I/O；`fio` → 原生 `io_uring` (QD=64) → 多线程 `O_DIRECT` 自动降级 |
| **网络测速与熔断** | `iperf3` 顺序跑（死节点易卡顿） | 并发 800ms 双栈健康探针 + 区域 Failover + 双向重传统计与拥塞告警 |
| **隐私与文件清理** | 默认上传 Geekbench，可能留临时文件 | 默认零上传、默认脱敏、默认 `--quick` 零落盘；支持自包含离线 HTML/SVG 与 JSON `diff` 回归门禁 |
| **加固环境兼容** | `/tmp noexec` 易失败 | 自动探测可执行目录绕过 `noexec`/SELinux；兼容 `cgroup v1/v2` 与无 `tar` 最小化镜像 |

---

## 常用命令与退出码

```bash
yabs-ng run [OPTIONS]                 # 执行基准测试（--quick / --full / --net / --gb 6 / --html / --json-out）
yabs-ng inspect-env [--probe-secs 5]  # 输出硬件 ABI、cgroup v1/v2 配额与隔离策略 JSON
yabs-ng diff base.json curr.json --fail-on-drift --fail-on-regression
yabs-ng verify --file <path> --sha256 <hex>
```

| 退出码 | 含义 |
| :---: | :--- |
| `0` | 执行成功，未触发任何门禁失败 |
| `2` | 开启 `--fail-on-downgrade` 且触发动态稳定性降级（超售/争抢/磁盘假死/网络拥塞） |
| `3` | `diff --fail-on-drift` 检测到 `BREAKING` 级测试环境漂移 |
| `4` | 供应链校验失败（SHA256 / Ed25519 不匹配，产物已自动销毁）或触发隐私硬门禁 |
| `5` | `diff --fail-on-regression` 检测到性能回退或稳定性退化 |

---

## 发布验证（Sigstore Cosign）

```bash
cosign verify-blob \
  --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp "^[https://github.com/Helloyryr/yabs-ng/.github/workflows/release.yml](https://github.com/Helloyryr/yabs-ng/.github/workflows/release.yml)@" \
  --certificate-oidc-issuer "[https://token.actions.githubusercontent.com](https://token.actions.githubusercontent.com)" \
  SHA256SUMS
sha256sum -c SHA256SUMS --ignore-missing
```

---

## Workspace 架构

- `yabs-core`：统一数据模型、测量信封（`MeasurementEnvelope`）与多维动态降级评级引擎
- `yabs-sys`：硬件指纹、`cgroup v1/v2`、CPU 亲和性隔离与资源预检
- `yabs-telemetry`：零堆分配热路径 1Hz 采样器与稳态统计
- `yabs-bench`：确定性 CPU、内存带宽/延迟、`io_uring`/多线程/`fio` 磁盘、双栈熔断网络与 Geekbench 调度
- `yabs-privacy`：主机名、IP 前缀保留、UUID/序列号与容器 ID 脱敏
- `yabs-supplychain`：SHA256 校验即销毁与 Ed25519 清单验签
- `yabs-report`：语义化 ANSI 真彩色自适应终端渲染与离线自包含 HTML/SVG 报告
- `yabs-cli`：双模式 CLI 入口与 CI 回归门禁
