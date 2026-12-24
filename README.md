# yabs-ng

**Deterministic Performance Instrument — Offline-First, Static Builds, Zero Residue by Default.**

`yabs-ng` 是一款用 Rust 打造的现代化服务器性能与稳定性体检仪器（Linux 提供零依赖静态 `musl` 单二进制，同时支持 macOS 本地运行）。它在兼容经典 YABS 横向标尺（`fio` / `iperf3` / 可选官方 `Geekbench 6/7`）的同时，内置 **4Hz 遥测与三阶段 CPU PSI 争抢分析、动态稳定性降级、内存多级缓存延迟、自适应防卡死磁盘引擎、内置 HTTP(S) 双栈网络测速与 `diff` 统计回归对比**，专治廉价/超售云主机“短跑高分、上线卡死”的痛点。

---

## 快速开始：简单版 vs 完整版

> **先分清两个概念**：`--quick` / `--full` 控制**测什么与测多久**；`--simple` / `--audit` 控制**终端展示的详细程度**（可自由组合）。
> 所有模式均内置**硬墙钟熔断与慢盘自适应缩容**，老旧低配 VPS 也不会卡死。

### 一、简单版（日常排雷，当前目录零文件残留）

**1. 离线快速体检（默认）** — 约 **15–30 秒**（硬上限 60s）｜测 CPU、内存、自适应磁盘｜输出精简真彩摘要，零落盘

```bash
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh
```

**2. 快速体检 + 网络测速** — 内置 HTTP(S) 优先使用 Cloudflare Anycast，失败或只测得单向时尝试 Hetzner、Vultr、OVHcloud，并按实际来源记录 TCP 延迟、抖动和吞吐。可用的 `iperf3` 会额外测试所有配置区域｜零落盘

```bash
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- --net
```

**3. 简单版 · 展开底层细节** — 约 **15–30 秒**（纯离线）｜测试项同默认模式，终端展开专家级 Audit 视图（PSI / THP / 虚拟化栈 / 内核缓解项）｜零落盘

```bash
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- --audit
```

### 二、完整版（深度审计，自动保存完整报告）

**1. 完整深度审计（`--full`）** — 约 **1.5–3 分钟**（整次默认封顶 4 分钟，网络阶段最多 60 秒）｜CPU 默认测量 30s（单核 6s、多核 24s）+ 内存大页/缓存 + 磁盘 + 全球 Anycast（可用 `iperf3` 时额外测 4 个区域）｜自动生成 **HTML/SVG、Markdown、JSON** 三件套

```bash
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- --full
```

**2. 纯离线深度审计** — 约 **45–90 秒**｜跳过外网测速（仍采集本地 TCP 栈与路由）｜同样生成完整本地报告三件套

```bash
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- --full --offline
```

**3. 长烤审计（`--soak`）** — 用于排查云主机前 1–2 分钟的突发积分耗尽与持续降频。默认单核 6 秒、多核 120 秒，磁盘健康且内存充足时延长每项磁盘测试，整轮默认封顶 360 秒。可用 `--cpu-secs` 调整多核时长（最长 600 秒），或用 `--max-duration` 设置整轮上限。磁盘大小仍遵循空间和低内存保护，`--disk-mb` 可覆盖目标大小。

```bash
yabs-ng run --soak --offline
yabs-ng run --soak --cpu-secs 180 --offline --skip-disk --skip-mem
```

报告注明实际 CPU 观测窗口。长窗口比较最初两轮与最后四轮，定位持续下降。统计使用完整的 187.5 ms 切片，长报告最多写入 120 个展示桶，保留平均吞吐、最低吞吐和峰值 CPU steal。

### 三、对标全网 Geekbench 6 榜单（可选）

仅在需要横向对比官方 Geekbench 6 跑分时使用 — 现代 EPYC/Ryzen 约 **2–4 分钟**，老旧无 AVX2 低配 CPU 约 **10–20 分钟**｜全程附带 4Hz 遥测护航防超售

```bash
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- \
  --gb 6 --upload --net
```

`--gb 6`（也可写作 `--geekbench 6`）优先使用 PATH 中的 `geekbench6`。Linux x86_64、Linux ARM64 和 macOS 默认下载官方 6.7.2 包并校验 SHA-256。`--upload` 允许 Tryout 将成绩和系统信息上传至 Geekbench。分数仅从 CLI 标准输出读取，不访问结果网页。若本地版本只打印链接，请更新 CLI。

### 四、常用快捷微调（已安装 `yabs-ng` 时）

```bash
# 完整测试并保存三件套报告，但终端保持精简摘要
yabs-ng run --full --simple

# 手机 SSH / 50 列窄屏 / 无 Unicode 老终端
yabs-ng run --width 50 --ascii

# 约 9 秒纯 CPU 体检（跳过内存与磁盘）
yabs-ng run --skip-mem --skip-disk

# 自定义时间上限（秒）与磁盘测试体积（MiB）
yabs-ng run --max-duration 45 --disk-size 128
```
---

## 测完你能看到什么？（测试结果说明）

无论是简单版还是完整版，底层都由同一份结构化契约（`ReportV1`）驱动，每一项结果都严格区分 **实测为 `0`** 与 **不可观测 `N/A`**，绝不伪造数据：

1. **系统与三层虚拟化栈（`System` / `Virt stack`）**
   - 自动拆分识别 **容器层**（Docker / Podman / Kubernetes / LXC / OpenVZ）、**Hypervisor 层**（KVM / Hyper-V / Nitro / Xen / Bare-Metal）与 **离线云厂商指纹**（AWS / Azure / GCP / OCI 等，零隐式外联）。
   - 精确按当前 `cpuset` / cgroup 限额统计真实物理与逻辑拓扑（如 `4 vCPU, 2P/4L` 或 Apple Silicon `8P+4E`），不把宿主机 96 核误报给 4 核容器。
   - Audit 环境摘要记录总内存、可用内存、Swap、磁盘工作目录所在文件系统的总容量与可用空间，以及 Uptime 和 1/5/15 分钟负载。
2. **CPU 算力与超售体检（`CPU` / `Contention`）**
   - **Native Index v3（套件修订 11）** 保留 v2 六项确定性工作负载，并加入 INT8 矩阵乘法和 FP32 高斯加 Sobel 图像滤波。Int、FP、AI 三组按 **50% / 30% / 20%** 加权几何平均计分，单核和多核使用同一组参考吞吐。
   - 参考吞吐由 Apple M4 Pro 与三代 AMD EPYC 联合标定。可用 `python3 ops/calibrate_cpu_v3.py --samples-json ops/cpu_v3_phase2_samples.json` 重现，也可重复传入 `--sample report.json REFERENCE_SCORE` 添加独立实测。`--gb 6` 仍可运行官方 Geekbench 6，并附带独立稳定性探针。
   - **三阶段 CPU PSI + `%Steal` + cgroup 限流 + 主频监控**：预检结束后，在 3 个连续的 200 ms 静默窗内同步采集 CPU PSI 和客户机 CPU 忙碌率，各取中位数。结合每核负载判断是否存在本机干扰，再分别观测单核与满载。`--full` 模式测量 6s 单核与 24s 多核，以多核窗口捕获 Burst 积分耗尽与降频衰减。
3. **内存吞吐与缓存层次延迟（`Memory`）**
   - 按探测到的真实 LLC（L3/L2）容量动态规划 `4 × LLC` 主存工作集，预热后交替测量 7 轮 `Read / Write / Copy`，报告各项中位数与 CV。各档指针追逐在整个工作集上随机跳转，报告 7 个窗口的中位延迟与实测范围。
   - 在 Linux 上自动探测 `MADV_HUGEPAGE` 与实际 PMD 大页映射，防止 4KB 页表抖动误杀 KVM 虚拟机内存评分；若受可用内存限制打不穿缓存，会诚实标记 `Cache coverage unverified` 而非给虚高分。
4. **磁盘真实响应与防作弊直写（`Disk`）**
   - 使用不可压缩 ChaCha8 数据流绕过透明压缩与缓存作弊，优先走 `fio` → 内置 Linux `io_uring` → 多线程 `O_DIRECT` 自动降级。
   - 单独运行 `4 KiB QD1 / QD4` 随机读写测低队列尾延迟。吞吐表记录 `4K / 64K / 512K / 1M` 的 `50/50 randrw` 读写合计带宽、IOPS 与 P50/P99。正式测试前以 500 ms 预探测决定是否缩容，空闲和压测期间的 I/O PSI 分开记录。
5. **双栈零腐烂网络测速（`Network`，仅 `--net` / `--full` 启用）**
   - 离线也可采集本地 TCP 拥塞算法（`bbr` / `cubic`）、qdisc、MTU 与双栈路由。
   - 内置 HTTP(S) 首先用 Cloudflare Anycast 测上传和下载。主源双向完成后结束 HTTP(S) 探测。主源失败或只测得单向时，按顺序尝试 Hetzner Falkenstein、Vultr Los Angeles 和 OVHcloud Roubaix 的公开下载端点。备用源只提供下载，报告会标注 `download-only fallback (upload not configured)`，并按来源分别记录已测方向。
   - 双栈 HTTP(S) 优先尝试 IPv6，握手 250 毫秒未完成就并发尝试 IPv4。同一轮测速会记住已成功回退的地址族。结果表的 `IP` 列标记实际使用的 `v4` / `v6`。
   - `--net` / `--full` 优先复用本机可用的 `iperf3`。缺失时，Linux 尝试使用系统包管理器静默安装（需要 root 或免密 `sudo -n`），macOS 尝试使用当前用户的 Homebrew。Debian/Ubuntu 优先选择仅客户端包，并为旧版预置禁启守护进程。安装后清理相关服务的运行状态和开机启用配置。安装预算上限为 60 秒，并受整次运行的剩余墙钟预算约束。
   - 使用 `--no-auto-install` 或 `YABS_NO_AUTO_INSTALL=1` 禁止改动系统软件包。普通 Quick、`--offline` / `--skip-net` 和 `--rtt-only` 均不启动安装器。Linux 上可用 [`--fetch-tools`](#临时静态-iperf3) 优先获取静态 `iperf3`。无法获取 `iperf3` 时保留内置 HTTP(S) 测速，并在报告中说明原因。
   - 启用区域 `iperf3` 测速且预算充足时，CLI 静默拉取 GitHub 巡检发布的区域镜像清单，最多等待 1.5 秒、读取 64 KiB。拉取或校验失败时使用内置镜像。可用 `--no-remote-manifest` 或 `YABS_NO_REMOTE_MANIFEST=1` 关闭自动拉取，或用 `YABS_NET_MANIFEST_URL` 指定其他 HTTPS 清单。显式 `--net-manifest` 优先。`--offline` 不发起任何网络请求。Audit 与 JSON 记录区域测速采用的清单来源。区域公益镜像全部不可达且 Cloudflare 双向测速健康时，评级仅作区域备注。
   - 使用 `iperf3` 时默认尝试所有配置区域。可用 `--reduce-net` 缩减覆盖，或用 `--net-manifest <本地JSON或HTTPS>` 指定其他节点。每个区域按同区镜像顺序容错，单区域最多 30 秒，网络阶段最多 60 秒。占线时轮换端口，不可达或超时则切换镜像。传输每方向至少 2 秒，保留 3.5 秒控制和收尾时间，RTT 达到 100ms 时保留 4.5 秒。全部候选均明确占线时标记 `busy`，评级仅作备注。
   - `yabs-ng net-catalog` 可离线导出内置清单。自定义 `iperf3` 节点可通过 `port` 和可选 `port_max` 指定端口池，明确占线时最多尝试三个端口。定时巡检从同一清单检查全部镜像并保留 30 天的 JSON 结果。
   - 每 6 小时另行检查已发布清单的 TCP 与 iperf3 控制握手。使用 Python 3.10+ 和 `jsonschema` 运行 `python3 ops/manifest_health.py --json-out report.json --filtered-out candidate.json`。可用 `--manifest catalog.json --dry-run` 离线检查本地清单，用 `--previous previous.json` 延续失败计数。忙率为占线回复占有效握手回复的比例。连续两次不可用会在 Actions 摘要中告警。候选文件仅含 iperf3 节点，整区不可用时保留原池，不自动发布。
6. **综合评级与落地建议（`VERDICT`）**
   - 给出 `CPU / MEM / DISK / NET` 四维等级（`S+ Apex`、`S Flagship`、`A High-End`、`B Upper Mid-Range`、`C Mid-Range`、`D Entry-Level`、`F Constrained`）及健康态（`PASS` / `WATCH` / `WARN` / `SKIP`）。
   - 只要检测到活跃超售争抢、高测量方差或存储严重尾延迟，立即动态降级并给出明确的生产部署建议。

---

## 临时静态 iperf3

在 Linux x86_64 和 aarch64 上，联网运行 `--net`、`--full` 或 `--soak` 时可以加 `--fetch-tools`。CLI 先检查 PATH；缺少 `iperf3` 时，读取签名清单或显式配置的二进制地址。下载、校验和执行在权限为 `0700` 的临时目录中完成，无需 root。退出或中断时清理目录和工具进程。Audit 和 JSON 记录 `fetched-static`、SHA256 与校验状态。

```bash
YABS_IPERF3_URL="$asset_url" YABS_IPERF3_SHA256="$trusted_sha256" \
  yabs-ng run --net --fetch-tools --no-auto-install --no-upload
```

- 可使用 `--manifest tools-manifest-v1.json --manifest-sig <hex> --pubkey <hex>`，按架构选择签名清单中的条目。`YABS_IPERF3_URL` 覆盖清单地址时，使用独立的 `YABS_IPERF3_SHA256`。下载使用 HTTPS，本机 mock 可使用数字回环 HTTP。
- 缺少可信哈希时，CLI 在发送请求前拦截。`--allow-unverified-download` 允许显式配置的无哈希产物，仍记录实际 SHA256。配置了哈希时，非匹配产物立即清理，测速回退到 HTTP(S)。
- 平台不支持、未配置静态来源或产物地址返回 HTTP 404/410 时，允许回退到现有守护安装流程。`--no-auto-install` 禁止该回退，同时保留静态获取。`--offline` 禁止工具下载。
- 手动工作流 **Build static benchmark tools** 从锁定的 ESnet 源码构建两个架构，比较两次构建的二进制，并上传 `static-tools-bundle`。包内含二进制、许可证、`SHA256SUMS` 和待签名的 `tools-manifest-v1.json`。将产物部署到清单中的 HTTPS 地址后，可以使用签名清单或已独立核验的 SHA256。

---

## 在线报告分享

`--net` 和联网的 `--full` 默认把脱敏 JSON 和 88 列终端快照上传到 `https://yabs-ng.vps-craft.com`。终端会显示 `Share URL`，例如 `https://yabs-ng.vps-craft.com/s/<id>`。持有链接的人可以读取报告。删除令牌单独保存在 JSON 报告同目录的 `.delete-token` 文件中（权限 `0600`）。直接输出到 stdout 时，密钥文件保存在当前目录。终端只显示文件路径，请妥善保管文件。删除报告时，读取令牌并向 `/api/v1/reports/<id>` 发送带 `Authorization: Bearer <token>` 的 DELETE 请求。

- `--offline` / `--skip-net` 优先关闭联网和分享。未显式启用网络时，默认 Quick 与单独 `--audit` 同样保持离线。
- `--no-upload`、`YABS_NO_UPLOAD=1` 或 `YABS_SHARE=0` 关闭报告分享，保留已启用的网络测速。Geekbench 的 `--upload` 控制独立的官方上传。
- `--share-endpoint <URL>` 覆盖 `YABS_SHARE_ENDPOINT`。自托管可以提供 HTTPS Origin 或完整的 `/api/v1/reports` 地址。测试可使用数字环回地址的 HTTP，例如 `http://127.0.0.1:8080`。
- `--no-redact` 仅作用于本地输出。共享副本重新脱敏，排除本地报告目录与文件链接，并在成功时提示 `Shared copy redacted`。
- 上传使用 gzip，经 DNS/TCP 短超时和最多 6 秒的总预算约束，也服从整次运行墙钟预算。服务暂停、限流或连接失败时保留本地报告和原有退出码。`--json-out -` 仍只在 stdout 输出报告 JSON，分享状态走 stderr。
- 网页的 88 列 ANSI 快照与本地渲染使用同一套分段函数和配色。短报告直接展示，完整 Audit 报告可按模块切换。终端的宽度、ASCII 或颜色选项仍由本地 CLI 控制。


## 安装方式

### 1. 一键安装至 `/usr/local/bin/yabs-ng`

`run.sh` 严格兼容 POSIX `sh`（支持 Alpine BusyBox `ash` 与 Debian `dash`），自动校验 `SHA256SUMS` 并清理临时文件：

```bash
curl -fsSL https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh | sh -s -- --install
```

如需在无网环境运行已下载的二进制：

```bash
sh run.sh --offline-bin /path/to/yabs-ng --sha256 <DIGEST> --quick
# 省略 --sha256 时自动校验同目录下 SHA256SUMS 中对应条目
```

在没有 NAT64 的纯 IPv6 主机上，可先用能访问 GitHub Releases 的机器下载对应架构的静态二进制、`SHA256SUMS` 和 `run.sh`，再复制到目标主机的同一个目录。保留二进制的发行文件名，以便匹配校验和。以下以 x86_64 为例，ARM64 使用 `yabs-ng-aarch64-unknown-linux-musl`。

```bash
sh ./run.sh --offline-bin ./yabs-ng-x86_64-unknown-linux-musl --audit --offline
```

### 2. 发行版原生包安装

以下命令对应 `v0.9.0` 发布后的包名。可下载版本以 Releases 页面为准。

前往 [GitHub Releases](https://github.com/Helloyryr/yabs-ng/releases/latest) 获取对应架构（`amd64` / `arm64` / `riscv64`）的安装包：

```bash
# Ubuntu 22.04–26.04 / Debian 11–13
curl -fsSLO https://github.com/Helloyryr/yabs-ng/releases/download/v0.9.0/yabs-ng_0.9.0_amd64.deb
sudo dpkg -i yabs-ng_0.9.0_amd64.deb

# Rocky / Alma / RHEL 8–10 / CentOS Stream / Fedora / openSUSE / Oracle / Amazon Linux
curl -fsSLO https://github.com/Helloyryr/yabs-ng/releases/download/v0.9.0/yabs-ng-0.9.0-1.x86_64.rpm
sudo rpm -ivh --nosignature yabs-ng-0.9.0-1.x86_64.rpm

# Alpine Linux (musl / BusyBox)
curl -fsSLO https://github.com/Helloyryr/yabs-ng/releases/download/v0.9.0/yabs-ng_0.9.0_x86_64.apk
sudo apk add --allow-untrusted ./yabs-ng_0.9.0_x86_64.apk

# Arch Linux
curl -fsSLO https://github.com/Helloyryr/yabs-ng/releases/download/v0.9.0/yabs-ng_0.9.0-1-x86_64.pkg.tar.zst
sudo pacman -U --noconfirm ./yabs-ng_0.9.0-1-x86_64.pkg.tar.zst
```

### 3. macOS 本地构建与运行（支持 Apple Silicon）

```bash
cargo run --release -p yabs-cli -- inspect-env
cargo run --release -p yabs-cli -- run --quick              # Simple 视图（含 CPU / 统一内存 / 磁盘）
cargo run --release -p yabs-cli -- run --audit --skip-disk  # Audit 视图（跳过磁盘）
```

Apple Silicon 会自动识别 P/E 核拓扑（如 `8P+4E`）、启用 ARM 硬件 `NEON` / `SHA2`，并通过 Mach 空闲页 + 非活跃页与 `sysctl` 缓存拓扑准确测量统一内存带宽；Linux 专属探针（cgroup/PSI/steal/THP）均诚实标注为平台不支持。

---

## 进阶用法：`diff` 横向选型与回归门禁

任何一次运行只要加上 `--json-out report.json` 即可保存完整测量信封，之后用 `yabs-ng diff` 做统计级对比（自动依据双方 `CV%` 计算合成噪声带，噪声范围内的微弱抖动标记为 `~ noise` 而非误报涨跌；跨不兼容算法版本自动标为 `INCOMPARABLE`）：

```bash
# 1. 横向对比两台不同商家的 VPS（默认 --mode compare）
yabs-ng diff provider-a.json provider-b.json

# 2. 导出 Markdown 对比表（可直接贴博客 / GitHub Issue）
yabs-ng diff provider-a.json provider-b.json --markdown

# 3. 同一台机器升内核/迁移后做自动化回归门禁（显著退化 >= 10% 返回退出码 2）
yabs-ng diff before.json after.json --mode regression --fail-on-regression 10 --json

# 4. 仅采集硬件 ABI、虚拟化、cgroup 与网络栈 JSON（不压测）
yabs-ng inspect-env [--probe-secs 5]

# 5. 校验文件哈希或清单签名
yabs-ng verify --file <path> --sha256 <hex>
```

### 自动化退出码约定

| 退出码 | 含义 |
| :---: | :--- |
| `0` | 执行成功，未触发任何门禁失败 |
| `1` | 参数、文件或解析错误，或 `diff --fail-on-drift` 命中 `BREAKING` 环境差异 |
| `2` | `run --fail-on-downgrade` 触发稳定性降级，或 `diff --fail-on-regression PCT` 命中超过噪声带的显著退化 |
| `4` | 供应链校验失败（SHA256 / Ed25519 不匹配，产物已自动销毁）或触发隐私硬门禁 |

---

## 与经典 YABS 的对比

| 维度 | 经典 YABS | `yabs-ng` |
| :--- | :--- | :--- |
| **形态与依赖** | Bash 脚本 + 外部工具 | 单静态 Rust `musl` 二进制（零运行时依赖，提供 `.deb`/`.rpm`/`.apk`/`.pkg.tar.zst`） |
| **CPU 与超售审计** | Geekbench 单次短跑 | 确定性多切片基准 / 可选 Geekbench 6/7 + 4Hz 遥测（`%Steal`、三阶段 PSI、cgroup、降频、`±CV%`） |
| **内存与缓存** | 无 | `4 × LLC` 动态工作集带宽 + `L1/L2/L3/DRAM` 指针追踪延迟 + Linux THP 大页实测 |
| **磁盘防作弊与保护** | 强依赖 `fio`（老盘易耗时过久） | ChaCha8 不可压缩直写 + `4K QD1/QD4` 独立尾延迟 + `fio` → `io_uring` → `O_DIRECT` 自动降级与慢盘自适应缩容 |
| **网络测速与寿命** | 依赖 `iperf3` 固定公共节点 | 内置零依赖 HTTP(S)/TCP 引擎 + 可选 `iperf3` + `--net-manifest` 外挂清单 + 超时熔断 |
| **隐私与文件清理** | 默认上传 Geekbench，易留残留 | 默认离线、默认脱敏、默认 `--quick` 零落盘；支持离线 HTML/SVG 与 `diff` 统计回归门禁 |
| **受限环境兼容** | `/tmp noexec` 或低配容器易失败 | 自动避让 `noexec`/SELinux；全兼容 `cgroup v1/v2`、1C/256M 受限容器与 19+ 发行版 |

---

## 安全校验、计量口径与架构

### 发布产物校验（Sigstore Cosign）

报告格式为 Schema `1.4.0`，当前测量套件为 Suite revision `11`。各阶段改动见 [CHANGELOG](CHANGELOG.md)。

```bash
cosign verify-blob \
  --bundle SHA256SUMS.sigstore.json \
  --certificate-identity-regexp "^https://github.com/Helloyryr/yabs-ng/.github/workflows/release.yml@" \
  --certificate-oidc-issuer "https://token.actions.githubusercontent.com" \
  SHA256SUMS
sha256sum -c SHA256SUMS --ignore-missing
```

<details>
<summary>展开查看：核心计量口径与受限环境保护细则</summary>

- **隔离与并发**：可用逻辑 CPU `<= 7` 时默认共享轻量采样，保留全部算力；`>= 8` 或显式传入 `--isolate` 时为遥测线程隔离独立核心（已知 SMT 时同步避开同核兄弟线程）。CPU 与内存复用同一负载线程计划。
- **CPU 波动与持续性**：每轮 3 秒，按固定顺序运行八项内核，每项两个 187.5 ms 切片。多核采用 Separate-Task 独立并发，各线程共享只读数据并持有自己的 scratch。单核与多核分别判断。仅当原始 IQR ≤ 5%，且对称截尾后吞吐提升超过 2% 的内核轮次占比 ≤ 25% 时，算力分才采用每轮 8 个子窗的截尾均值，按实测时长加权。否则整个阶段按实际完成量和墙钟耗时计分。稳定性分析独立使用未截尾的原始切片，按同一内核的全轮次吞吐归一化，再计算 CV、IQR 和 P95 floor（P05）。长窗衰减比较前两轮和最后四轮。`--quick` 默认 1/2 轮单核/多核，`--full` 默认 2/8 轮，短预算缩短整轮。
- **内存预算与大页**：主存延迟目标 `max(64 MiB, 4 × LLC)`，Linux 支持时按实际 PMD 页大小对齐。带宽与延迟缓冲分别受限于可用内存的 `25%`（上限 `2 GiB`），可用内存 `128–384 MiB` 时进一步限制到 `32 MiB` 并禁用主动大页请求，低于 `128 MiB` 时跳过内存测试。
- **磁盘响应与自适应**：磁盘健康仅由独立的 `4 KiB QD1 / QD4` 随机读写 P99（每项 `>= 100` 次 I/O）判定（`> 5 ms` 关注，`> 20 ms` 降级）；大块高队列仅评估吞吐。正式压测前执行 500ms 预探测并按盘速与可用空间自动缩放测试文件，空间不足 `96 MiB` 时优雅跳过。
- **硬时间预算与目录探测**：`--quick` / `--full` 总预算上限分别为 `60s` / `240s`（`--max-duration` 可覆盖），磁盘阶段上限 `25s`，网络阶段上限 `60s`。`--audit` 使用所选档位的预算。工作目录按 `--work-dir` → `TMPDIR` → `/tmp` → `/var/tmp` → 当前目录依次探测。
- **严格离线与隐私**：默认离线运行；传入 `--offline` 时硬拒绝 `--net`、`--fetch-tools`、`--upload` 与 `--gb`。默认自动脱敏主机名、IP（保留网段前缀）、UUID、序列号与容器 ID。

</details>

<details>
<summary>展开查看：9-Crate Workspace 模块化架构与规范文档</summary>

- `yabs-core`：版本化数据契约 `ReportV1`、三态观测 `Metric<T>`、评级枚举与统计级 `diff` 引擎。
- `yabs-pal`：Linux / macOS 跨平台抽象层（硬件与三层虚拟化探测、cpuset 拓扑、cgroup v1/v2、内存页、本地网络栈、资源预检与测量信封）。
- `yabs-scoring`：零系统依赖纯函数评分引擎 `evaluate(&ReportV1)`（拆分 `cpu/mem/disk/net/verdict` 规则与真实硬件锚点库）。
- `yabs-telemetry`：4Hz 低开销后台遥测与稳态/分位数统计。
- `yabs-bench`：确定性 CPU（跨架构 FP32 SIMD 分发）、内存带宽/延迟、`io_uring`/多线程/`fio` 自适应磁盘、内置 HTTP(S)/`iperf3` 网络引擎与 Geekbench 调度。
- `yabs-privacy`：默认隐私脱敏与安全边界保护。
- `yabs-supplychain`：SHA256 校验即销毁与 Ed25519 清单验签。
- `yabs-report`：Simple / Audit 双视图自适应终端渲染（50/88 列快照锁死）、`diff` 表格、Markdown 与自包含离线 HTML/SVG。
- `yabs-cli`：双模式 CLI 编排、分阶段墙钟预算守卫（`stage`）与回归门禁。

详细规范见：[计量规范](docs/SPEC-METROLOGY.md) · [Schema 兼容规则](docs/SCHEMA-COMPATIBILITY.md) · [ReportV1 契约](schema/README.md) · [节点清单 Schema](schema/net-manifest-v1.schema.json) · [依赖架构](docs/ARCHITECTURE.md) · [贡献指南](CONTRIBUTING.md)

</details>
