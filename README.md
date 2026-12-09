# yabs-ng

**Deterministic Performance Instrument — Offline-First, with static Linux builds.**

`yabs-ng` 是一款用 Rust + `musl` 打造的现代化 Linux 性能与稳定性体检仪器（单静态二进制约 `1.4–1.8 MB`，零运行时依赖）。它在兼容原版 YABS 行业横向标尺（`fio` / `iperf3` / 可选官方 `Geekbench 6/7`）的同时，内置 **4Hz 隔离遥测、动态稳定性降级引擎、内存吞吐与多级缓存延迟、原生 Linux `io_uring` 高队列异步磁盘引擎、默认隐私脱敏与可复现构建校验**，专治廉价/超售云主机“短跑高分、上线卡死”的痛点。

---

## 核心特性

- **双模式分层体验**
  - **快速体检（默认 `--quick`）**：约 `20–30s` 完成、**当前目录零文件残留**（纯终端真彩色输出）。
  - **深度审计（`--full`）**：`30s` 持续 CPU 稳态窗口抓 Burst 积分耗尽与降频、全 5 区域双栈测速，并自动产出离线自包含 HTML/SVG、Markdown 与 JSON 报告。
- **抓出原版测不出来的超售与争抢**：独立线程以 4Hz 采集 `%Steal`、`CPU/Mem/IO PSI`、cgroup v1/v2 限流与主频波动；实时检测高争抢、高抖动、磁盘假死（`I/O Stalled`）及网络严重重传（`Net Congestion`），并动态降级 `VERDICT` 与适用场景建议。
- **内存带宽与工作集延迟**：按实际 LLC 容量规划数据规模，沿阶梯工作集执行 64B Sattolo 单环指针追踪，并记录 Linux THP 申请结果和 PMD 大页的实际映射。报告注明缓存覆盖不足和未达到的内存目标。
- **分层虚拟化探测**：分别显示容器、Hypervisor 与云平台，以及客户机可观测的气球、KSM 和 cgroup 限流数据。
- **磁盘吞吐与响应延迟分开测量**：吞吐结果按块大小记录实际引擎和队列深度。4 KiB QD1、QD4 的直写随机读写独立采样，只有这两项的 P99 参与磁盘健康告警。吞吐引擎依次尝试 `fio`、内置 Linux `io_uring`、多线程直接 I/O。
- **双栈熔断网络测速**：先并发 800ms 双栈（IPv4/IPv6）TCP 健康探测并秒级绕过死节点，再串行跑 `iperf3 -P 8` 双向带宽与双向重传统计。
- **全发行版生产加固兼容**：覆盖 19+ 主流发行版（Ubuntu 22.04–26.04、Debian 11–13、Rocky/Alma 8–10、CentOS Stream、Oracle/Amazon Linux、Fedora、openSUSE、Alpine、Arch；支持 `cgroup v1/v2`、IPv6-only 路由、OpenVZ 与非 root 虚拟化识别、`/tmp noexec` & SELinux 避让，并自适应 `< 78` 列手机 SSH/窄终端紧凑卡片布局；每次发版提供 `.deb` / `.rpm` / `.apk` / `.pkg.tar.zst` 与三端静态 ELF）。
- **零信任供应链与默认隐私脱敏**：默认不上传任何主机数据，主机名/IP/UUID/容器 ID 自动脱敏；`run.sh` 强制校验 `SHA256SUMS`，发布产物附带 Sigstore Cosign 无密钥签名并经过 CI 字节级可复现构建门禁。

---

## 快速开始

### 1. 一键零信任运行（POSIX `sh`，无需 `bash`）

```bash
# 快速体检（离线、零落盘、约 20–30s，自适应终端真彩色）
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh

# 快速体检 + 3 区域双栈网络实测（EU-West / US-East / AP-East）
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- --net

# 深度审计（30s CPU 稳态 + 全 5 区域测速 + 自动生成 HTML/SVG、Markdown 与 JSON）
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- --full

# 兼容原版 YABS 标尺：官方 Geekbench 6 + 10s 混合抖动探针 + 4Hz 隔离遥测护航
# 注：日常自用排雷直接跑默认模式（离线约 20–30s，加 --net 约 1 分钟内）即可；
# 仅需横向对齐全网 Geekbench 6 榜单时再加 --gb 6（现代 EPYC/Ryzen 约 2–4 分钟，老旧无 AVX2 低配 CPU 通常需 10–20 分钟）。
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- \
  --gb 6 --upload --net --fetch-tools --allow-unverified-download
```

### 2. 原生包安装（Ubuntu / Debian / RHEL 系 / Alpine / Arch）

前往 [GitHub Releases](https://github.com/Helloyryr/yabs-ng/releases/latest) 获取对应架构（`amd64` / `arm64` / `riscv64`）的安装包。以下命令以已发布的 v0.7.3 为例。

```bash
# Ubuntu 22.04–26.04 / Debian 11–13
curl -fsSLO https://github.com/Helloyryr/yabs-ng/releases/download/v0.7.3/yabs-ng_0.7.3_amd64.deb
sudo dpkg -i yabs-ng_0.7.3_amd64.deb
yabs-ng run --net

# Rocky Linux 8/9/10 (RHEL 系)
curl -fsSLO https://github.com/Helloyryr/yabs-ng/releases/download/v0.7.3/yabs-ng-0.7.3-1.x86_64.rpm
sudo rpm -ivh --nosignature yabs-ng-0.7.3-1.x86_64.rpm
yabs-ng run --net

# Alpine Linux (musl / BusyBox)
curl -fsSLO https://github.com/Helloyryr/yabs-ng/releases/download/v0.7.3/yabs-ng_0.7.3_x86_64.apk
sudo apk add --allow-untrusted ./yabs-ng_0.7.3_x86_64.apk

# Arch Linux
curl -fsSLO https://github.com/Helloyryr/yabs-ng/releases/download/v0.7.3/yabs-ng-0.7.3-1-x86_64.pkg.tar.zst
sudo pacman -U --noconfirm ./yabs-ng-0.7.3-1-x86_64.pkg.tar.zst
```

或使用引导脚本直接安装二进制至 `/usr/local/bin/yabs-ng`：

```bash
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- --install
```

---

## 与原版 YABS 的能力对比

| 维度 | 经典 YABS | `yabs-ng` |
| :--- | :--- | :--- |
| **实现形态** | Bash 脚本 + 外部依赖 | 单静态 Rust `musl` 二进制（`1.4–1.8 MB`，提供 `.deb`/`.rpm`） |
| **CPU 与超售审计** | Geekbench 单次短跑 | 内置确定性压测 / 可选官方 Geekbench 6/7 + 全程 4Hz 隔离遥测（`%Steal` / PSI / cgroup / 降频 / Burst 衰减） |
| **内存与缓存层次** | 无 | 内置 Seq Read/Write/Copy 带宽 + L1/L2/L3/DRAM 延迟 |
| **磁盘防作弊与引擎** | `fio`（遇缺或受限即跳过） | ChaCha8 不可压缩直写 + P50/P99 尾延迟 + PSI I/O；`fio` → 原生 `io_uring` (QD=64) → 多线程 `O_DIRECT` 自动降级 |
| **网络测速与熔断** | `iperf3` 顺序跑（死节点易卡顿） | 并发 800ms 双栈健康探针 + 区域 Failover + 双向重传统计与拥塞告警 |
| **隐私与文件清理** | 默认上传 Geekbench，可能留临时文件 | 默认零上传、默认脱敏、默认 `--quick` 零落盘；支持自包含离线 HTML/SVG 与 JSON `diff` 回归门禁 |
| **加固环境兼容** | `/tmp noexec` 易失败 | 自动探测可执行目录绕过 `noexec`/SELinux；兼容 `cgroup v1/v2` 与无 `tar` 最小化镜像 |

---

## 常用命令与退出码

```bash
yabs-ng run [OPTIONS]                 # 执行基准测试（--quick / --full / --net / --gb 6 / --html / --json-out）
yabs-ng run --offline --isolate       # 尝试给遥测线程保留独立 CPU
yabs-ng run --audit --ascii --md-out report.md
yabs-ng run --full --simple           # 完整测量与导出，终端显示简版
yabs-ng inspect-env [--probe-secs 5]  # 输出硬件 ABI、cgroup v1/v2 配额与隔离策略 JSON
yabs-ng diff base.json target.json
yabs-ng diff base.json target.json --mode regression --fail-on-regression 10 --json
yabs-ng verify --file <path> --sha256 <hex>
```

| 退出码 | 含义 |
| :---: | :--- |
| `0` | 执行成功，未触发任何门禁失败 |
| `1` | 参数、文件或解析错误，或 `diff --fail-on-drift` 命中 BREAKING 环境差异 |
| `2` | `run --fail-on-downgrade` 触发稳定性降级，或 `diff --fail-on-regression PCT` 发现超过噪声带且达到阈值的退化 |
| `4` | 供应链校验失败（SHA256 / Ed25519 不匹配，产物已自动销毁）或触发隐私硬门禁 |

默认在 7 个及以下可用逻辑 CPU 上共享测量资源，在 8 个及以上尝试隔离。已知 SMT 拓扑时，隔离模式也会从负载掩码中移除采样 CPU 的同核线程。CPU 和内存共用负载线程计划。对于严格离线运行，`--offline` 会拒绝 `--net`、`--fetch-tools`、`--upload` 和 `--gb`。

横向选型用默认的 `diff --mode compare`。同机回归用 `--mode regression`，可附加 `--fail-on-regression PCT` 作为自动化门禁。输出支持 `--markdown`、`--json` 和适合窄屏的 `--ascii`。

离线执行已有二进制可用 `sh run.sh --offline-bin /path/to/yabs-ng --sha256 DIGEST --quick`。省略 `--sha256` 时校验同目录下 `SHA256SUMS` 中与文件名匹配的条目。

## 终端视图与报告

默认快速体检使用 Simple 视图。`--audit` 可以为同一测量配置显示详细报告，`--full` 默认采用 Audit 视图。`--full --simple` 适合只在终端看摘要，同时保存完整报告。使用 `--ascii` 可获得纯 ASCII 终端文本，使用 `--md-out report.md` 可指定 Markdown 路径，使用 `--no-md` 可关闭完整模式的自动 Markdown 导出。

### macOS 本地运行

`cargo run --release -p yabs-cli -- inspect-env` 可查看 Darwin CPU 拓扑、内存、存储与虚拟化基础信息。`cargo run --release -p yabs-cli -- run --offline --skip-disk` 可运行离线 CPU 和内存测试。Apple Silicon 会记录实际执行的 NEON 内核。macOS 的内存预算基于 Mach 空闲页和非活跃页，Linux 专有遥测会标明不可采集。

## 测量结果与 JSON 格式

- `P95 floor` 是吞吐样本的 P05。它与 P50 的差距描述短时掉速。持续衰减比较长窗口前段均值和稳态均值，至少需要 18 个吞吐样本。短窗口仍可显示 P50，至少 8 个有效样本才报告 P05。
- 磁盘健康只使用独立的 4 KiB 低队列深度探针。每个探针至少采到 100 次 I/O 才报告 P99。任一探针的 P99 超过 5 ms 会提示关注，超过 20 ms 会触发降级。吞吐表中的 P50/P99 用于描述对应负载。
- 内存延迟的主存目标为 `max(64 MiB, 4 × LLC)`。已知可用内存时，两组带宽缓冲与各个独立延迟工作集均受 25% 预算约束，预算上限为 2 GiB。可用内存未知时采用 16 MiB 的保守预算。未确认越过相关 LLC 时，报告仍保留实测读数并说明评分资格。Audit 报告分别显示 `MADV_HUGEPAGE` 的结果和采样前后的 PMD THP 字节数。虚拟机里的延迟参与内存评分需要两次观测均确认完整覆盖。
- 带宽评分按每组共享同一 LLC 的线程核算工作集。绑定成功后，每组的单个数组合计须达到对应 LLC 的两倍。线程未绑定且可能跨 LLC 时，按任一线程可能独占一个 LLC 的情况核算。
- 虚拟化数据来自本地内核和硬件接口。气球驱动、KSM 扫描状态、当前气球页和 KSM 共享页分别报告。cgroup 节流周期比例使用当前 cgroup 的累计计数。
- [ReportV1 契约与兼容规则](schema/README.md) 定义了版本、单位、缺测语义和旧报告读取规则。当前输出为 Schema `1.4.0`，套件修订号为 `7`。

---

## 发布验证（Sigstore Cosign）

当前开发版本为 `0.8.2-dev`。`0.8.x` 是多环境实测校准期，报告 Schema 处于候选稳定阶段。报告格式与测量套件分别记录版本。

```bash
cosign verify-blob \
  --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp "^https://github.com/Helloyryr/yabs-ng/.github/workflows/release.yml@" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
  SHA256SUMS
sha256sum -c SHA256SUMS --ignore-missing
```

---

## 受限环境与网络端点

- `run` 默认离线。`--audit` 也可离线采集本地 TCP 栈和路由信息。只有 `--net` 或 `--full` 开启外联，`--full --offline` 可保留完整本地报告。
- Quick 与 Audit 的总预算分别为 60 秒和 240 秒，`--max-duration` 可覆盖。磁盘阶段最多 25 秒，网络阶段最多 60 秒，均受总预算约束。磁盘预探测决定工作集大小，`--disk-size` 与 `--disk-mb` 是等效的显式 MiB 覆盖，仍受空间安全余量约束。
- `--work-dir` 与 `--disk-dir` 等效。写入受限时按 `TMPDIR`、`/tmp`、`/var/tmp`、当前目录选择本地工作目录。有效可用内存低于 128 MiB 时跳过内存工作集。
- `--net-manifest` 接受本地 JSON 或 HTTPS URL。 [节点清单 Schema](schema/net-manifest-v1.schema.json) 定义了下载 URL、可选上传 URL 和 TCP/iperf3 节点。公网端点全部不可用时标记 `UNVERIFIED`。HTTP(S) 传输由内置客户端完成，系统无需另装 iperf3。

## Workspace 架构

- `yabs-core`：序列化契约 `ReportV1`，包含测量信封、三态观测和评分数据结构。
- `yabs-pal`：Linux 与 macOS 平台接口，负责系统探测、CPU 亲和性与隔离、内存页、遥测计数器、资源预检和测量信封。
- `yabs-scoring`：纯函数 `evaluate(&ReportV1)`，供实时运行和保存的报告共用。
- `yabs-telemetry`：使用平台计数器完成 4Hz 采样与稳态统计。
- `yabs-bench`：确定性 CPU、内存带宽/延迟、`io_uring`/多线程/`fio` 磁盘、双栈熔断网络（含独立镜像表 `net_mirrors`）与 Geekbench 调度
- `yabs-privacy`：主机名、IP 前缀保留、UUID/序列号与容器 ID 脱敏
- `yabs-supplychain`：SHA256 校验即销毁与 Ed25519 清单验签
- `yabs-report`：模块化自适应终端渲染（`terminal/`，配 50/88 列 Golden Snapshot）与离线自包含 HTML/SVG 报告
- `yabs-cli`：模块化双模式 CLI 入口（`cli` / `runner` / `output` / `commands`）与 CI 回归门禁

参见 [计量规范](docs/SPEC-METROLOGY.md)、[Schema 兼容规则](docs/SCHEMA-COMPATIBILITY.md)、[依赖架构](docs/ARCHITECTURE.md) 和 [贡献指南](CONTRIBUTING.md)。
