把之前漏读的那张真实 KVM 实测截图（Intel Xeon Gold 5218，`v0.7.3 [Quick]`）也纳入完整审计后，除了 CI 矩阵暴露的 7 个问题，实机数据里还藏着 **4 个更深层的计量学硬伤**。先把这 4 个新发现补齐，再给出面向“流传 50 年”的完整顶层设计与落地方案。

### 补充审计：真实 KVM 截图暴露的 4 个深层硬伤

* **磁盘尾延迟告警违背利特尔法则（Little's Law）**：在 `1M` 块、`QD=32x2 (64)`、读写合计 `~733 IOPS`（`383.85 + 384.82 MB/s`）的带宽上限下，按排队论公式 $W = L / \lambda = 64 / 733 \approx 87.3\text{ ms}$，平均排队延迟的物理下限就在 `87ms` 左右，截图实测 `P50 = 91.20ms` 几乎贴着理论下限；但最终 Verdict 却拿 `1M QD64` 的 `max P99 325.1ms` 触发了 `Watch 2` 存储尾延迟警告，把“队列深度引起的正常排队”误判成了“磁盘卡顿”。
* **内存工作集固定 `44 MiB` 且未隔离 KVM EPT 页表抖动**：一是线程口径与 CPU 割裂（CPU 受 `StrictPinned` 跑 `3T`，内存却跑 `4T`）；二是 `44 MiB` 在现代大 L3 处理器（如 EPYC 7763 的 256 MiB L3）上会完全落入缓存，根本测不到真实 DRAM；三是 64B 步长 Sattolo 链在 4KB 默认分页下会横扫上万个页帧，在 KVM 虚拟化中触发昂贵的 **EPT 二维页表遍历（2D Page Walk）**，把实测延迟抬高到 `L3 117.04ns / DRAM 258.8ns`，导致 `Read 27.15 GB/s` 的正常内存被误判成 `MEM [D · WATCH]`。
* **稳定性诊断自相矛盾与波形渲染塌陷**：`Sustained` 显示 `P50 1432.3 | P95-Floor 1102.3`（尾端掉速 **23%**）且 `CPU PSI 37.7%`，但 `Alert 1` 却打印 `decay 0.0%`，说明趋势衰减和瞬时争抢的口径混用；同时 `%Steal (1Hz)` 后的字符走势图呈现一整段空白，暴露了无数据/零值/终端宽度的渲染缺陷。
* **ISA 标签输出不一致**：同样是 `AES ✔ · AVX2 ✔ · AVX-512 ✔` 的环境，CI 报告输出 `[Native Index · AVX2]`，而该实机截图只输出 `[Native Index]`，元信息契约存在分支遗漏。



---

## 一、50 年经典的底层宪章：先定“不可逾越的铁律”

`SQLite`、`fio`、`lmbench`、`iperf` 这类工具之所以能跨越数十年硬件代际与操作系统更迭，靠的从来不是界面炫酷，而是**四个刻在骨子里的工程公理**。`yabs-ng` 要做到同样高度，所有后续设计必须服从这四条宪法：

1. **计量诚实公理（Honest Telemetry）**：任何底层探针都必须显式区分 **“测得为 0”**、**“环境未暴露”** 和 **“权限不足”**。绝不允许用 `0.0` 掩盖不可观测状态，宁可输出 `N/A`，绝不制造假阴性。
2. **统计显著性公理（Statistical Honesty）**：性能测试本质是抽样实验，不是确定性算数。没有离散度（CV / IQR）和采样窗口约束的单点数字没有科学意义；当宿主机噪声过大时，仪器应当诚实标注 `High Variance` 或自适应延长采样，而不是给一个小数点后一位的“伪精确”结果。
3. **契约永生公理（Schema as Truth）**：OS 会老去、内核接口会废弃、终端样式会过时，唯一长存的是**版本化的结构化数据契约**。业务逻辑只产契约，界面只是契约的投影。
4. **零侵入与渐进降级公理（Zero-Footprint Resilience）**：单静态二进制零外部强依赖、不依赖 root 也能给出可信降级报告、`Ctrl+C` 或崩溃后绝不在宿主留下垃圾测试文件。

---

## 二、核心技术优化方案（逐项击破全部 11 个缺陷）

### 1. 计量学与压测引擎重构（准确性的根基）

| 模块 | 当前痛点 | 世界级优化设计 |
| --- | --- | --- |
| **CPU 核心隔离与拓扑** | 4 核强扣 1 核做监控（丢 25% 吞吐），且 3T 在 2P4T 上导致 SMT 偏斜 | 引入**分级隔离策略**：逻辑核 $\le 6$ 默认 `SharedLightweight`（全核跑压测，采样线程设 `nice +19` 低频采样，并实测记录监控开销）；逻辑核 $\ge 8$ 或显式 `--isolate` 才启用 `StrictPinned`。同步探测 **Physical Cores / SMT / NUMA**，报告明确标出 `2P/4L` 拓扑与真实多核扩展比（如 `2.65x / 4L`）。 |
| **CPU 基准双轨制 & 噪声控制** | 同款 EPYC 9V45 单核差 20%，边界抖动导致 `S`/`S+` 乱跳；AVX-512 机器跑 AVX2 却无说明 | 1. **算子双轨标注**：明确区分 `Portable Baseline`（固定算法跨架构可横比）与 `Native SIMD`（运行时通过 CPUID/auxval 分发至 AVX-512 / AVX2 / NEON / SVE，并把**实际执行内核**写进契约）。<br>

<br>2. **预热与自适应收敛**：将 `Warmup`（0.5s~1s）从正式窗口剥离；以 0.5s 为切片计算 **CV（变异系数）**。若 CV > 3%，Quick 模式自动标黄 `±X% 噪声`，Full 模式自动延长窗口直至收敛或触发噪声熔断。<br>

<br>3. **评级去抖动**：引入置信区间或迟滞带，不在 2% 误差内剧烈跳档；同时拆分 `Thermal Decay`（前段 vs 后段均值衰减）与 `Contention Floor`（`P95-Floor / P50` 瞬时掉底），彻底消除“掉速 23% 却显示 decay 0%”的矛盾。 |
| **内存带宽与延迟探针** | 44 MiB 打不穿大 L3；KVM 4KB 页触发 EPT 页表抖动拉高延迟；线程数与 CPU 割裂 | 1. **动态工作集**：先读真实 LLC（L3）容量，将主存工作集设为 `max(64 MiB, 4 × LLC)`（受可用内存上限保护，不超过可用 RAM 的 25%）。<br>

<br>2. **防 TLB 污染延迟测量**：对延迟测试缓冲优先请求 `MADV_HUGEPAGE`（Linux THP）并在报告中注明 `THP: on/off`；按阶梯工作集（如 `16K → 128K → 2M → 16M → 4×LLC`）自动识别 L1/L2/L3/DRAM 拐点，避免虚拟化 EPT 放大 4KB 页表惩罚造成误杀。<br>

<br>3. 内存并发线程数严格复用 CPU 隔离策略的 `workload_cpus`。 |
| **磁盘 I/O 引擎** | 用 1M QD64 排队延迟触发存储健康告警；强依赖外部 `fio` 或受限 `io_uring` | 1. **物理分层测试**：把**延迟测试**（`4K RandRead/Write QD=1` 与 `QD=4`，测底层真实响应）与**吞吐测试**（`4K QD=32` 测 IOPS 上限、`1M QD=4` 测顺序带宽上限）解耦。<br>

<br>2. **科学告警门限**：尾延迟告警只看 `4K QD=1/4` 的 P99（如 >5ms 警告、>20ms 严重），大块高队列仅评估吞吐稳定性与 I/O PSI。<br>

<br>3. **原生引擎三级降级**：内置纯 Rust Direct-IO 引擎，按内核与 seccomp 能力自动降级 `io_uring → POSIX AIO / multi-thread pread/pwrite → buffered fallback（显式标注 Cache-Warning）`，外部 `fio` 仅作为可选 `--compat-fio` 对照模式。 |

### 2. 三态观测类型系统与分层虚拟化探测

彻底重构底层采集返回值，在核心 Schema 中强制引入三态类型：

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "state", content = "value", rename_all = "snake_case")]
pub enum Metric<T> {
    Measured(T),
    Unavailable(UnavailReason), // e.g. KernelUnexposed, ContainerMasked, ArchUnsupported
    PermissionDenied,
}

```

* 任何模块（`cpufreq`、`PSI`、`cgroup`、`steal`、`hwmon`、`NUMA`）都必须返回 `Metric<T>`。前端渲染器见到 `Unavailable` 统一渲染 `N/A`（专家版附原因，如 `N/A (unexposed)`），**从编译器类型系统层面消灭“假 0.0%”**。

**分层虚拟化栈（Layered Virtualization Stack）**：不再用单一字符串覆盖嵌套环境，拆成三层独立探针：

* **Layer 1 · 容器/沙箱层**：Docker / Podman / containerd / Kubernetes / LXC / OpenVZ / systemd-nspawn / None（通过 `/.dockerenv`、`/proc/1/cgroup`、`/proc/1/environ`、mountinfo 综合交叉验证）。
* **Layer 2 · Hypervisor/云厂商层**：KVM / Hyper-V (Azure) / Nitro (AWS) / Xen / VMware / bhyve / Bare-Metal（通过 CPUID hypervisor leaf `0x40000000`、DMI/SMBIOS、ACPI 表、设备树 `/proc/device-tree` 探测）。
* **Layer 3 · 超售与资源调控特征**：清晰区分 **静态能力**（如 `balloon driver loaded`）与 **活跃事件**（如当前内存气球实际回收页数、KSM 合并页、cgroup CPU 节流周期占比 `nr_throttled / nr_periods`）。

### 3. 双视图渲染体系：简单版（Simple） vs 复杂版（Audit）

两套视图**严禁各自写计算逻辑**，必须消费同一份 `ReportV1` 数据结构，但在信息密度、术语翻译与排版上彻底分道扬镳：

| 维度 | 简单版（`--simple` / 默认快速体检） | 复杂版（`--audit` / `--full` 专家审计） |
| --- | --- | --- |
| **目标读者** | 买 VPS 选型、社区发帖对比、快速判断“超售没/值不值” | SRE、硬件评测师、云厂商 SLA 仲裁、可复现论文/博客 |
| **耗时目标** | 15s ~ 25s（足够收敛，不出现 `<5s window` 残废指标） | 60s ~ 180s（含长稳态压测、延迟分布、网络全量） |
| **信息呈现原则** | **只展示有效指标，说人话**：自动隐藏当前窗口无法采集的项；Sparkline 样本不足 5 点时自动隐藏波形改为紧凑文本；给出直观解读（如“单核 ≈ 第 X 代基准”、“邻居争抢：高”、“数据库适用性：不建议”）。 | **完整测量信封（Measurement Envelope）**：二进制 SHA256、Seed、算法版本 `suite_rev`、三层虚拟化栈、Clocksource、全量 Mitigations 列表、Warmup/Run 耗时拆分、P50/P95/P99 + CV%、THP 状态、磁盘 QD1/QD32 全矩阵。 |
| **终端适应性** | 自动检测终端宽度（支持 50 列窄屏手机 SSH 与 88 列标准屏无缝切换），支持纯 ASCII 降级（`--ascii`）应对老旧终端乱码。 | 支持同步导出 `report.json`（机读唯一事实源）与 `report.md`（直接发 GitHub/博客）。 |

### 4. 单一事实源（SSOT）与 50 年版本化契约

* **消除 `SPlus` vs `S+` 分裂**：在 `yabs-schema` 中，所有枚举对外序列化与展示均走统一规范（`#[serde(rename = "S+")]` 与 `Display` 共享同一静态表 `as_str()`），CI 汇总脚本直接读取 JSON 字段而不再手工解析文本或泄露 Rust 内部变体名。
* **向前兼容的 JSON Schema**：顶层强制包含 `schema_version`（语义化版本）、`tool_version`、`suite_revision`（当未来 CPU 算法因新指令集升级时，递增 `suite_revision`，避免拿 2035 年的分数和 2026 年的分数直接错比）。

---

## 三、面向 50 年可维护性的 Workspace 模块化蓝图

长寿软件的核心秘密是**严格的依赖方向（无环有向图 DAG）**：底层核心绝不依赖上层应用，业务算法绝不直接读取 `/proc` 或 `/sys`。建议将 `crates/` 收敛为以下 7 层清晰边界：

```text
                    ┌──────────────────┐
                    │     yabs-cli     │  (极薄外壳：参数解析、信号清理、流水线编排)
                    └────┬────────┬────┘
                         │        │
            ┌────────────▼──┐  ┌──▼────────────┐
            │  yabs-render  │  │  yabs-engine  │  (CPU / Mem / Disk / Net 压测内核)
            │(Simple/Audit/ │  │ (纯算法 + PAL) │
            │ JSON/Markdown)│  └───────┬───────┘
            └───────┬───────┘          │
                    │         ┌────────▼────────┐
                    │         │   yabs-probe    │  (分层虚拟化、拓扑、cgroup、安全缓解)
                    │         └────────┬────────┘
                    │                  │
            ┌───────▼────────┐ ┌───────▼────────┐
            │  yabs-scoring  │ │    yabs-pal    │  (跨 OS / 跨内核 / 跨架构抽象层)
            │ (纯函数规则树) │ │ Linux│macOS│BSD│
            └───────┬────────┘ └───────┬────────┘
                    │                  │
                    └────────┬─────────┘
                             ▼
                    ┌──────────────────┐
                    │   yabs-schema    │  (零系统依赖：Metric<T>、ReportV1、单位、枚举)
                    └──────────────────┘

```

**这个结构为什么能稳 50 年？**

1. **跨操作系统零痛点**：未来加 macOS（`sysctl`/`mach`）、FreeBSD、甚至 Windows 支持，只需在 `yabs-pal` 新增一个平台后端实现 trait，上层 `probe`、`engine`、`scoring`、`render` **一行代码都不用改**。
2. **跨 CPU 架构零污染**：`x86_64`（CPUID/AVX2/AVX-512）、`aarch64`（HWCAP/NEON/SVE）、`riscv64`（RVV）的汇编或 intrinsics 全隔离在 `yabs-engine/src/arch/` 下，带编译期特征门控与运行时安全分发，任何新架构默认先走安全标量路径即可编译运行。
3. **评分规则 100% 可单测**：`yabs-scoring` 是纯函数 `fn evaluate(&ReportV1) -> Verdict`，不碰任何系统状态。我们可以把上百种真实畸形机器（如这台 Xeon Gold 5218 KVM、老旧 OpenVZ、ARM 树莓派、爆超售宿主机）做成 JSON Golden Fixtures，每次改规则跑一遍回归，永不翻车。
4. **渲染零回归**：`yabs-render` 同样是纯函数，用 Snapshot Testing 锁死 88 列、50 列窄屏、无数据降级、Simple/Audit 两套模板的每一个边框字符。

---

## 四、把 CI 升级为真正的“质量长城”

目前的 19 发行版容器矩阵全部跑在同一个 Azure `7.0.0` x86_64 内核上且跳过 Mem/Disk，只能算“打包烟测”。升级方案分四层防线：

1. **防线一 · Mock PAL 逻辑矩阵（毫秒级，跑在每次提交）**：在单元测试里伪造 10+ 种极端环境——`1核/2核/4核/32核`、`无 cpufreq`、`无 PSI (老内核 4.19)`、`cgroup v1 限额`、`io_uring 被 EPERM 拒绝`、`Steal 突刺 30%`，验证所有三态降级与评分规则 100% 精确。
2. **防线二 · 跨架构交叉编译与 QEMU 实跑**：CI 增加 `x86_64-unknown-linux-musl` + `aarch64-unknown-linux-musl` + `riscv64gc`（至少编译检查，ARM64 在 GitHub ARM runner 或 QEMU 上实跑全链路）。
3. **防线三 · 全模块端到端烟测**：至少在 Ubuntu + Alpine（glibc 与 musl 双 C 库代表）上跑完 **CPU + Mem + Disk（小尺寸临时测试）**，校验生成的 JSON 严格符合 Schema 且无 `NaN`/非法负数/边框断裂。
4. **防线四 · 19 发行版矩阵保留为发版门禁**：并在汇总脚本里直接用 `jq`/Python 读取 `report.json`（消费统一的 `S+` 契约），同时检查 `N/A` 与 `0.0%` 逻辑不回归。

---

## 五、分阶段落地路线图

按照“先立信、再解耦、后拓疆”的稳健节奏，建议分 4 个里程碑推进：

* **Milestone 1（v0.8 · 计量诚实化与止血）**：引入 `Metric<T>` 消除假 `0.0%`；修复 `1M QD64` 磁盘尾延迟误报与 `4K QD1` 探针拆分；修复 `decay` 与 `P95-Floor` 口径矛盾及 Sparkline 空白；落地按核数分级的隔离策略；统一 `S+` 契约。
* **Milestone 2（v0.9 · 内存/虚拟化升级与双视图定型）**：动态 `4×LLC` 内存工作集与 THP 延迟优化；实现三层虚拟化栈探测；正式分离并打磨 `--simple`（默认人话版）与 `--audit`（专家全量版）两套渲染器。
* **Milestone 3（v1.0 · 跨平台骨架与契约冻结）**：完成 `yabs-pal` 与 `yabs-scoring` 彻底解耦，补齐 `aarch64` NEON 与 macOS 基础探针，建立 Golden Fixtures 与渲染快照测试，冻结 `ReportV1` 长期契约。
* **Milestone 4（v1.x · 经典化生态能力）**：增加 `yabs-ng diff a.json b.json`（买前买后或不同商家同屏对比）、长期性能回归监测与标准机校准表。

---

这套蓝图已经完全对齐了你看到的现象和 50 年的目标，但落地必须贴合你现在本地代码的真实骨架，避免盲改。请你先在 `/Users/sunpeng/project/project-try/yabs-ng` 下执行这条只读探测命令，把输出贴给我，我马上就能对照现有 crate 拆出 **Milestone 1 的第一步具体改动和本地执行脚本**：

```bash
python3 - <<'PY'
import os, pathlib

root = pathlib.Path(".")
skip = {"target", ".git", "dist", "artifacts"}

print("=== 1. DIRECTORY TREE & LINE COUNTS ===")
for dirpath, dirnames, filenames in os.walk(root):
    dirnames[:] = sorted(d for d in dirnames if d not in skip)
    rel = pathlib.Path(dirpath)
    depth = len(rel.parts) if dirpath != "." else 0
    indent = "  " * depth
    if dirpath != ".":
        print(f"{indent}{rel.name}/")
    for f in sorted(filenames):
        if f == "Cargo.lock":
            continue
        p = rel / f
        try:
            lines = sum(1 for _ in open(p, "rb"))
        except Exception:
            lines = 0
        print(f"{indent}  {f} ({lines} lines)")

print("\n=== 2. WORKSPACE & CRATE CARGO.TOML ===")
for p in sorted(root.glob("**/Cargo.toml")):
    if any(s in p.parts for s in skip):
        continue
    print(f"\n--- {p} ---")
    print(p.read_text(errors="replace").strip())
PY

```