cat <<'EOF' > README.md
# YABS-NG · Deterministic Linux Performance Instrument

> 从脆弱的 Bash 胶水脚本升级为**可复现构建、隔离遥测、隐私优先、支持环境漂移差分**的单二进制 Linux 性能计量仪器。

[![CI](https://github.com/Helloyryr/yabs-ng/actions/workflows/ci.yml/badge.svg)](https://github.com/Helloyryr/yabs-ng/actions/workflows/ci.yml)
[![Release](https://github.com/Helloyryr/yabs-ng/actions/workflows/release.yml/badge.svg)](https://github.com/Helloyryr/yabs-ng/actions/workflows/release.yml)

---

## 核心特性

1. **零依赖静态单二进制（Rust + musl）**：`x86_64` / `aarch64` / `riscv64gc` 三端体积约 1.0–1.2 MB，直读 Linux `sysfs`、`cgroup v2`、`/proc/pressure`（PSI）与 `/proc/mounts`，不依赖 `bash` / `awk` / `tar` / `locale`。
2. **双层可复现（Build + Provenance）**：CI 内置双独立目录从零重编可复现门禁与 Sigstore Cosign 签名；每次运行均输出一等 **`MeasurementEnvelope`**（含运行时自检 SHA256、PRNG 种子、cgroup 配额、调频器、漏洞缓解摘要与隔离模式），支持 `yabs-ng diff` 自动分离**环境漂移**与**真实性能回归**。
3. **Harness 隔离与零堆分配 1Hz 遥测**：在 $\ge 4$ 核主机上通过 `sched_setaffinity` 将 1Hz 采样线程绑定至专用控制核，热路径预打开文件描述符并复用栈缓冲区，并实测披露自身 CPU 开销。
4. **定性四档分级 + “高分低稳”动态降级修正**：实时采集 `%steal`、cgroup 限流、CPU/Mem PSI、主频跌落、突发到持续衰减及气球内存/KSM 信号，杜绝短时突发跑分掩盖严重超售。
5. **离线防作弊压测引擎（Offline-First）**：内置确定性 ChaCha8 高熵生成器（配合 `O_DIRECT` 封堵 ZFS/Btrfs/NVMe 透明压缩作弊）与混合算力引擎；外部组件支持 Ed25519 + SHA256 强校验（篡改产物立即销毁）。
6. **隐私优先与自包含审计报告**：默认零外传、默认开启脱敏（隐藏主机名、UUID、BIOS 序列号、容器 ID，IP 仅保留 `/24` 或 `/48` 网段），本地生成零外链单文件 HTML/SVG 报告。
7. **资源护航与网络熔断**：启动前感知 `MemAvailable` 与 cgroup 剩余配额，低于 1.5 GiB 自动切换轻量模式防止 OOM；`--net` 区域探针支持毫秒级超时熔断与镜像 Failover。

---

## 算力四档定性标尺与动态修正

| 定性等级 | 参考标尺 CPU（常见 VPS 宿主芯） | Geekbench 5 单核 | Geekbench 6 单核 | 典型适用场景 |
| :--- | :--- | :---: | :---: | :--- |
| 🟢 **入门 / 低端级** (`Low-End / Legacy`) | Celeron J1900、老旧 Xeon E5 v2/v3/v4、早期低频 ARM | `< 750` | `< 950` | 轻量代理、探针监控、静态博客、冷备存储、低并发脚本 |
| 🔵 **中端 / 主流级** (`Mid-Range / Balanced`) | Intel N100 / i7-6700K、AMD EPYC 7002/7003、Xeon 3 代 | `750 ~ 1350` | `950 ~ 1650` | 常规建站、中小型数据库、Docker 微服务、常规测试环境 |
| 🟣 **高端 / 性能级** (`High-End / Performance`) | Ryzen 9 5900X、EPYC 9004 (Genoa)、Xeon 4/5 代高频版 | `1350 ~ 2000` | `1650 ~ 2500` | 高并发 API 网关、重度数据库、联机游戏服、轻量转码、CI/CD |
| 🟠 **旗舰 / 怪兽级** (`Flagship / Extreme`) | Ryzen 9 7950X / 9950X、EPYC 9275F (Turin)、Core i9-14900K | `> 2000` | `> 2500` | Rust/C++ 大型项目高频编译、低延迟量化、AI 推理预处理 |

> **动态降级规则**：当压测期间检测到 `Avg(%st) > 5%`（或 `P95 > 10%`）、`cgroup throttled > 5%`、`CPU PSI > 10%`、核心主频跌落 `> 15%`、持续算力衰减 `> 20%` 或伴随压力的气球内存/KSM 超售信号时，定性结果将自动追加降级警示（例如：`高端算力 · ⚠️ 严重超售/限频/降频（稳定性降级）`）。

---

## 快速上手（Linux VPS）

### 1. 一行命令直接运行（自动识别 x86_64/ARM64/RISC-V + 强制 SHA256 验签后执行）

```bash
# 默认离线脱敏模式（零外传，本地生成自包含 HTML/SVG 报告）
curl -fsSL [https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh](https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh) | sh

# 启用区域 TCP 熔断探针并导出 JSON
curl -fsSL [https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh](https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh) | sh -s -- --net --json-out baseline.json

# 校验并安装到 /usr/local/bin/yabs-ng（便于长期复用与执行 diff）
curl -fsSL [https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh](https://raw.githubusercontent.com/Helloyryr/yabs-ng/main/run.sh) | sh -s -- --install
```

### 2. 手动下载并校验发布产物（以 `x86_64` 为例，ARM64 替换为 `aarch64`）

```bash
VER="v0.1.0"
ARCH="x86_64-unknown-linux-musl"
BASE="[https://github.com/Helloyryr/yabs-ng/releases/download/$](https://github.com/Helloyryr/yabs-ng/releases/download/$){VER}"

curl -fsSLO "${BASE}/yabs-ng-${ARCH}"
curl -fsSLO "${BASE}/SHA256SUMS"
grep "yabs-ng-${ARCH}" SHA256SUMS | sha256sum -c -
chmod +x "yabs-ng-${ARCH}"
```

### 3. 常用运行方式

```bash
# 默认模式：严格离线 + 自动脱敏 + Swiss-Watch 终端输出 + 本地自包含 HTML/SVG 报告
./yabs-ng-x86_64-unknown-linux-musl run

# 启用区域 TCP 熔断探针，并同时导出 JSON 供后续 diff 对比
./yabs-ng-x86_64-unknown-linux-musl run --net --json-out baseline.json

# 仅探测内核 ABI、cgroup 限额、隔离方案与前置降级计划（不压测）
./yabs-ng-x86_64-unknown-linux-musl inspect-env --probe-secs 3

# 对比两次测试的测量条件漂移与性能回归
./yabs-ng-x86_64-unknown-linux-musl diff baseline.json today.json --fail-on-drift --fail-on-regression
```

### 4. 自动化巡检退出码约定（供 `ops/fleet-bench.sh` 与 CI 消费）

| Exit Code | 含义 |
| :---: | :--- |
| `0` | 执行成功，未触发任何门禁告警 |
| `2` | 触发 `--fail-on-downgrade` 稳定性降级门禁 |
| `3` | `diff` 检测到 `BREAKING` 级别 `MeasurementEnvelope` 环境漂移 |
| `4` | `verify` 零信任供应链 SHA256 校验失败（可疑产物已销毁） |
| `5` | `diff` 检测到超出阈值的性能回归 |

---

## Workspace 架构与本地可复现构建

```text
crates/
├── yabs-core/          # 纯领域模型：MeasurementEnvelope、四档定性、动态修正与 Diff
├── yabs-sys/           # 原生内核 ABI：sysfs / cgroup v2 / 虚拟化与超售指纹 / sched_setaffinity / 降级护航
├── yabs-telemetry/     # 零堆分配 1Hz 隔离遥测采样器（%steal / cgroup / PSI / cpufreq）
├── yabs-supplychain/   # Ed25519 strict 验签、SHA256 失败即销毁、离线硬门禁
├── yabs-bench/         # 确定性 ChaCha8 不可压缩 CPU & O_DIRECT 磁盘引擎 + 并发熔断网络探针
├── yabs-privacy/       # 默认脱敏器（IP /24 & /48、主机名、UUID、BIOS 序列号、容器路径）
├── yabs-report/        # Swiss-Watch 终端渲染器 + 零外链单文件 HTML/SVG 审计报告
└── yabs-cli/           # CLI 入口（run / inspect-env / diff / verify / demo-verdict）
ops/
├── Makefile            # 三端静态构建与双目录从零可复现验证（verify-repro）
└── fleet-bench.sh      # 极薄多节点巡检编排层
```

本地验证单元测试与逐字节可复现构建：

```bash
cargo test --workspace --locked
make -f ops/Makefile verify-repro
```
EOF
