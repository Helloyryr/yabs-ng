YABS-NG v1.0.1 精准修复与端到端验收规格书
0. 执行铁律（必须严格遵守）
先审计再动手：修改每个模块前，先检索并阅读现有实现，确认根因后再动代码，严禁凭猜测重写已有正常逻辑。

保护 ReportV1 契约向后兼容：yabs-schema 中已冻结的 ReportV1 字段不得删除或改名；新增字段统一使用 #[serde(default, skip_serializing_if = "Option::is_none")] 或兼容默认值，保证 v1.0.0 生成的 JSON 仍可无损反序列化。

坚持 Offline-First 与诚实计量：严禁任何隐式网络请求（如访问云厂商 IMDS 169.254.169.254）；严禁用 0.0 伪装不可读传感器；严禁在 Simple 视图隐藏已触发风险的真实争抢信号。

先写失败测试再修复：每个工单都必须补充对应的 Mock-PAL 单测或渲染 Snapshot 测试，先复现问题，再写实现直至 cargo test --workspace 全绿。

Task 1 [P0]：修复 CPU PSI 静默漏报与容器争抢评级脱节
现象与根因
在容器/cgroup 争抢场景下，%Steal 通常为 0.0%，真实排队延迟体现在 CPU PSI。v1.0.0 中 ubuntu:24.04 实测 CPU PSI = 9.8%（单核损失 10.1%）、debian:12 实测 CPU PSI = 6.4%，但 Simple 视图仅输出 CPU wait : 0.0% host steal 且 Verdict 仍判 [PASS] No instability observed。

精确修复要求
PSI 采集精度升级（yabs-pal / yabs-engine）：

检查当前 /proc/pressure/cpu 的读取方式。如果读取的是 avg10（10 秒指数衰减均值），短测窗口会被测试前的容器启动噪声污染。

改为在压测正式窗口起止点读取 some total= 微秒累计值，精确计算窗口内真实排队占比：
window_cpu_psi_pct = (total_end_us - total_start_us) / elapsed_us * 100.0（钳位在 0.0..=100.0）。

仅当内核不支持 total 差值时才降级读取 avg10，并在 Audit 视图标明口径；若 /proc/pressure/cpu 不存在或不可读，返回 Unavailable(KernelUnexposed)。

评分规则统一（yabs-scoring）：

将 CPU 争抢评估合并为统一维度，取 host_steal、cpu_psi、cgroup_throttled_pct 三者中的最严重状态：

正常（PASS）：steal 低于 2.0% 且 cpu_psi 低于 5.0% 且 cgroup_throttle 低于 2.0%。

关注（WATCH）：steal 在 2.0% 至 5.0% 或 cpu_psi 在 5.0% 至 15.0% 或 cgroup_throttle 在 2.0% 至 10.0%。

警告（WARN）：steal 达到 5.0% 及以上 或 cpu_psi 达到 15.0% 及以上 或 cgroup_throttle 达到 10.0% 及以上。

触发 WATCH 时，Verdict 文案禁止输出 No instability observed，应输出 [WATCH] Elevated CPU queue contention（具体列出触发源，如 CPU PSI 9.8%）；触发 WARN 时输出 [WARN] Active CPU contention。

Simple 视图显式呈现（yabs-render）：

将 CPU wait 升级为 Contention（或 CPU wait 综合行），同时覆盖已测得的 steal 与 PSI（以及非零 cgroup throttle）：

全部健康时：None observed (0.0% steal · 1.8% PSI)（未暴露项不伪造为 0，直接省略或在全不可测时显示 Unobservable in this environment）。

触发 WATCH/WARN 时：优先把异常项放在最前，例如 Elevated — 9.8% CPU queue wait (PSI), 0.0% steal。

验收标准
新增 Golden Fixture：steal = 0.0% + cpu_psi = 9.8% 必须输出 CPU [S · WATCH]，Simple 视图必须出现 9.8% 与 PSI，且不得出现 No instability observed。

新增对照 Fixture：steal = 0.0% + cpu_psi = 1.8% 保持 PASS。

Task 2 [P0]：核查并修复 Intel Xeon 8370C Freq Drop 退化为 N/A
现象与根因排查
v0.7.3 在 Azure Xeon Platinum 8370C（ubuntu:26.04 / debian:11 / archlinux）均可读出 Governor: schedutil 与 Freq drop: 0.1%~0.3%；v1.0.0 在同款 Xeon 8370C（fedora:latest）却输出 N/A。

精确修复要求
先做代码审计：检查 yabs-pal 与 yabs-engine 中所有涉及 cpufreq、scaling_cur_freq、cpuinfo_cur_freq、scaling_governor、freq_drop 的代码，逐一排查以下 3 类过度门控：

是否在检测到容器环境时一刀切返回 Unavailable，误杀了宿主机实际暴露的 /sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq；

是否硬性依赖 scaling_governor 或 scaling_max_freq 同时可读才允许计算 freq_drop；

是否因采样频率仅 1Hz，导致 4 秒短测样本数不足（如要求至少 5 个样本）而被判为 N/A。

确立正确的传感器读取与降级链：

仅按“实测文件是否可读且数值合法（大于 0）”判定可用性，严禁仅因处于容器内就跳过读取。

频率传感器优先级：

/sys/devices/system/cpu/cpu*/cpufreq/scaling_cur_freq（按当前进程可用 cpuset 过滤，取均值/中位数）

/sys/devices/system/cpu/cpu*/cpufreq/cpuinfo_cur_freq

若上述 sysfs 均不存在或权限拒绝，直接返回 Unavailable(KernelUnexposed) 或 PermissionDenied（不要拿静态不变的 /proc/cpuinfo cpu MHz 冒充实时调频，除非确认该值随负载动态变化）。

降频基准计算：若 scaling_max_freq 不可读，以测试初期峰值频率（前 25% 采样点的最大值）作为基准计算 freq_drop_pct = max(0.0, (baseline - tail_median) / baseline * 100.0)。

提升遥测采样率至 4Hz（250ms）：

将后台遥测采样间隔从 1000ms 优化为 250ms（4Hz），单次读取开销仍低于 0.08%，但即使 4 秒短测也能稳定收集 14~16 组样本，彻底解决样本不足导致的 Freq Drop N/A 与趋势图稀疏问题。

验收标准
Mock-PAL 单测覆盖三种场景：

容器内 + scaling_cur_freq 可读（无 scaling_governor）→ 必须返回 Measured(freq_drop)，不得为 N/A；

容器内 + 无 cpufreq 目录（模拟 AMD Azure 节点）→ 必须返回 Unavailable(KernelUnexposed)，渲染为 N/A，不得为 0.0%；

4 秒短测窗口内 4Hz 采样 → 至少产出 12 组有效采样点。

Task 3 [P1]：补齐受限 cpuset 下的 CPU 物理/逻辑拓扑与多核扩展比
现象与目标
fedora:latest（Intel Xeon 8370C）4T 多核（6962）反而比 3T（7352）慢 5.3%，扩展比仅 1.76x；而 EPYC 7763 4T 扩展比达 3.32x。不展示物理/逻辑拓扑与扩展比会让用户误以为测试程序异常。

精确修复要求
精确的 cpuset 范围拓扑探测（yabs-pal / yabs-probe）：

Linux：先通过 sched_getaffinity（并与 cgroup cpuset.cpus.effective 取交集）获取当前进程真正可用的逻辑 CPU 集合 allowed_cpus。严禁扫描整个宿主机 /sys/devices/system/cpu/cpu*，避免 4 vCPU 容器误报成 96 物理核。

仅遍历 allowed_cpus，读取每个 CPU 的 topology/physical_package_id 与 topology/core_id，去重统计 (package_id, core_id) 数量作为 physical_cores，allowed_cpus.len() 作为 logical_cpus。

若内核或 Hypervisor 屏蔽了拓扑文件（文件不存在或解析失败），physical_cores 返回 Unavailable（不盲猜）。

macOS：通过 sysctl 读取 hw.physicalcpu、hw.logicalcpu，在 Apple Silicon 上额外读取 hw.perflevel0.physicalcpu（P-cores）与 hw.perflevel1.physicalcpu（E-cores）。

Schema 与派生指标（yabs-schema）：

新增可选结构 topology: Option<CpuTopology>（含 logical_cpus、physical_cores: Metric、smt_active: Metric、perf_levels）。

新增 scaling_ratio: Option<f64>（mc_score / sc_score，保留两位小数）。

视图展示（yabs-render）：

CPU 规格行显示拓扑：如 4 vCPU (2P/4L)（若 physical_cores 不可读则仅显示 4 vCPU；Apple Silicon 显示如 10 cores (4P+6E)）。

多核分数后附扩展比：Multi 6962 (4T · 1.76x)。

验收标准
单测验证：模拟 96 核宿主机、当前 allowed_cpus = [0, 1, 2, 3] 且两两共享 core_id（core_id = [0, 0, 1, 1]），探测结果必须精确为 2P/4L、smt_active = true，而不是 96P。

Task 4 [P1]：虚拟化栈去重归一化与全量离线云厂商识别
现象与目标
System 行出现冗余的 Docker, containerd；

AWS 成功识别 Nitro │ AWS，但 18 台 Azure 节点只识别出 Hyper-V 漏掉了 Azure。

精确修复要求
容器运行时层级归一化（yabs-probe）：

建立明确的主从归并规则，禁止直接把所有命中特征用逗号平铺：

Docker 吸收 containerd 与 runc（Simple 视图只显示 Docker；Audit 视图显示 Docker (via containerd)）；

Podman 吸收 conmon / crun / runc；

Kubernetes 与底层运行时组合为 Kubernetes（Simple）或 Kubernetes (containerd)（Audit）；

LXC / OpenVZ / systemd-nspawn 保持独立识别。

离线云厂商指纹表（yabs-probe，严格零网络请求）：

综合读取 /sys/class/dmi/id/{sys_vendor,product_name,bios_vendor,chassis_asset_tag,board_vendor,product_uuid}、ACPI 特征与内核版本后缀，覆盖主流云商：

Azure：chassis_asset_tag == "7783-7084-3265-9085-8269-3286-77"（微软官方 Azure VM 标识），或 sys_vendor 含 Microsoft Corporation 且（product_name 为 Virtual Machine 且内核 release 含 -azure 或存在 Azure DMI 特征）。注意区分普通个人电脑上的本地 Hyper-V，不可把本地 Hyper-V 误判为 Azure。

AWS：bios_vendor / sys_vendor 含 Amazon EC2，或 product_uuid 前缀 EC2/ec2，或 Nitro PCI vendor 0x1d0f。

GCP：product_name 含 Google Compute Engine 或 bios_vendor == "Google"。

Oracle Cloud (OCI)：chassis_asset_tag == "OracleCloud.com"。

其他常见 VPS/云商：Alibaba Cloud、Tencent Cloud、DigitalOcean、Hetzner、Vultr、Linode/Akamai、OVHcloud（均通过 DMI 静态字符串匹配）。

统一输出顺序与分隔符：Container │ Hypervisor │ Cloud（例如 Docker │ Hyper-V │ Azure、Docker │ Nitro │ AWS；某层为空则自动省略，不留多余分隔符）。

验收标准
Mock-PAL 单测覆盖：

Docker + containerd cgroup 同时存在 → Simple 输出 Docker，Audit 输出 Docker (via containerd)；

Azure DMI tag 7783-7084-3265-9085-8269-3286-77 + Hyper-V → 输出 Hyper-V │ Azure；

纯本地 Hyper-V（无 Azure tag 且无 -azure 内核）→ 仅输出 Hyper-V，不误判 Azure。

Task 5 [P1]：重铸 Simple 视图排版规范与评级命名区分度
现象与目标
v1.0.0 Simple 视图存在冒号不对齐、CPU 型号长短导致结构行跳变、skipped) 孤字换行、[Custom]/Seed/JSON Provenance 信息越界、重复提示 skipped、S 与 S+ 同名 Flagship 等问题。

精确修复要求
统一键值对对齐与断行引擎（yabs-render）：

实现通用布局函数 render_kv_block(rows, label_width, total_width)：

所有标签右补空格对齐到固定列宽（如 12 字符），冒号绝对垂直对齐；

值超长时按词自动换行并缩进到值起始列；实现简单的防孤字平衡（若最后一行只剩 1 个短词且不超过总宽的 18%，适当前移一个词避免出现孤立的 skipped)）。

同时支持宽屏（默认 88 列）与窄屏（YABS_WIDTH=50 或自动检测终端宽度）。

锁定 CPU 固定两行结构（杜绝随字符串长度跳行）：

无论 CPU 型号长短，第 1 行固定输出“处理器型号 + 拓扑”，第 2 行固定输出“单核/多核分数 + 扩展比 + 波动率 + 实际执行内核”，结构永不漂移。

严格切分 Simple 与 Audit 信息边界：

Simple 顶栏：去掉 [Custom]（按实际测试范围展示 Quick / Standard / CPU-Only）与 Seed: 0x59414253（Seed、Binary SHA256、Mitigations、Governor、NUMA、Cgroup 全部收归 --audit）。

Simple 底部：仅当用户显式传入 --json-out 时输出 Report JSON : /path（不再用晦涩的 JSON Provenance）；默认末尾给出一行引导：Tip         : Run with --audit for full telemetry & reproducibility envelope.。

消除重复提示：当部分模块被跳过时，在 Scope 或 Verdict 中只说明一次（如 CPU-Only (mem/disk/net skipped)），Best For 不再重复括号后缀。

S+ 与 S 评级文案解耦（yabs-scoring）：

建立清晰的七档 Profile 名称映射（统一放进 yabs-schema 或 yabs-scoring 唯一静态表）：

S+ → Apex

S  → Flagship

A  → High-End

B  → Upper Mid-Range

C  → Mid-Range

D  → Entry-Level

F  → Constrained

Simple 视图目标版式参考（88 列标准屏）
Plaintext
╭──────────────────────────────────────────────────────────────────────────────────────╮
│  YABS-NG v1.0.1 [CPU-Only] · Performance Instrument            2026-12-08 16:20 UTC  │
│  Mode: Offline-First (No-Upload) │ Privacy: Redacted                                 │
╰──────────────────────────────────────────────────────────────────────────────────────╯

▸ PERFORMANCE SUMMARY
  System      : Ubuntu 24.04.5 LTS │ x86_64 │ Docker │ Hyper-V │ Azure
  CPU         : AMD EPYC 9V74 80-Core Processor (4 vCPU, 2P/4L)
                Single 3567 (±3.8%) │ Multi 10395 (4T · 2.91x) [Native · AVX2]
  Contention  : Elevated — 9.8% CPU queue wait (PSI), 0.0% host steal

▸ VERDICT
  Scorecard   : CPU [S · WATCH]
  Profile     : Flagship (CPU-Only) · [WATCH] Elevated CPU queue contention
  Best For    : Compute-heavy tasks; verify host stability before latency-sensitive
                production workloads
  Elapsed     : 4.7s (mem/disk/net skipped)
  Report JSON : /out/report.json
验收标准
为 Simple 视图建立 Snapshot 测试，分别覆盖：短型号 CPU（Intel(R) Xeon(R) 6975P-C）、长型号 CPU（AMD EPYC 7763 64-Core Processor）、全模块（CPU+Mem+Disk）以及 YABS_WIDTH=50 窄屏模式，断言所有冒号列索引一致且每行可见字符宽度不超过目标宽度。

Task 6 [P1]：落地单核/多核分片离散度（CV% / IQR）与置信度标注
现象与目标
同款 AMD EPYC 9V74 单核在 10 个容器间出现 11.2% 极差，但单次报告缺乏方差或置信度指示，用户无法区分“硬件性能本来偏低”还是“测试瞬间遭遇宿主机波动”。

精确修复要求
分片计时与预热剥离（yabs-engine）：

在单核与多核压测前执行独立的 Warmup 阶段（短测 300ms、标准/审计 800ms），Warmup 不计入正式得分。

将正式压测窗口切分为固定子切片（每片 250ms，短测单核/多核各 8 片左右；长测 500ms 一片），记录每个切片的吞吐分数数组 samples。

主分数采用 中位数（Median）（对单次宿主机抖动毛刺天然鲁棒），同时计算：

cv_pct：stddev(samples) / mean(samples) * 100.0

iqr_pct：(p75 - p25) / p50 * 100.0

sample_count：samples.len()

Schema 与置信度分级（yabs-schema / yabs-scoring）：

在 CPU 结果中新增可选字段：sc_cv_pct、mc_cv_pct、sc_iqr_pct、mc_iqr_pct、confidence（High：CV 低于 3.0%；Moderate：3.0% 至 6.0%；Noisy：6.0% 及以上）。

若 sc_cv_pct 或 mc_cv_pct 达到 6.0% 及以上，触发 WATCH 级别提示：High measurement variance (±X.X% CV) — noisy host or turbo fluctuation。

视图展示（yabs-render）：

Simple 视图：紧跟单核分数展示紧凑波动率，如 Single 3567 (±3.8%)（若样本不足则省略）。

Audit 视图：完整展示单核/多核的 CV%、IQR%、Slices 数量与 Confidence 等级，以及 Warmup 与 Run 耗时拆分。

验收标准
单测注入稳定切片数组（波动 0.5%）→ confidence == High，不降级；

单测注入剧烈波动切片数组（CV = 8.2%）→ confidence == Noisy，触发 WATCH 提示并在 Simple 与 Audit 视图均可见 ±8.2%。

Task 7 [P0 质量门禁]：补齐端到端全模块 & 跨架构 CI 验收集群
现象与目标
现有 19 组 CI 矩阵全是 x86_64 + Linux 容器 + CPU-only 短测，导致 Milestone 1~3 的核心成果（动态 4×LLC + THP 内存测试、4K QD1 与 1M 解耦磁盘测试、--audit 全量视图、aarch64 NEON、macOS 原生探针）均未在真实环境中接受端到端自动化校验。

精确修复要求
在 .github/workflows/ci.yml 中新增以下 4 个不可绕过的验证 Job，并配套一个 Python 契约校验脚本 ops/verify_report_contract.py：

Job A · Linux 全模块端到端验证（glibc + musl 双代表）：

在 ubuntu-latest 原生 runner 与 alpine:latest 容器内分别执行完整链路（启用 CPU + Memory + 小尺寸 Disk，如 64~128 MiB 临时文件），同时产出 --simple、--audit、窄屏 YABS_WIDTH=50 以及 report.json。

运行 ops/verify_report_contract.py 执行硬断言：

schema_version 合法，无 NaN/Infinity；

全局 JSON 与终端文本禁止出现 Rust 内部变体名 SPlus；

Memory 工作集满足 working_set ≥ 4 * detected_llc（或显式记录受可用内存比例上限保护）；

Disk 报告包含 4K QD1 独立延迟探针，且高队列大块（1M）排队延迟不会误触发尾延迟告警；

退出后宿主临时测试目录零残留文件；

终端渲染每行显示宽度严格不越界，边框无断裂。

Job B · ARM64 (aarch64) 实跑验证：

使用 ubuntu-24.04-arm runner（若仓库计划不支持则使用 cross + QEMU user-mode）构建 aarch64-unknown-linux-musl 并实跑 --audit --skip-disk --skip-net。

校验输出中明确标注 aarch64 与 NEON 执行内核，且无 x86 假设导致的 panic 或非法字段。

Job C · macOS (Apple Silicon) 实跑验证：

使用 macos-15（或 macos-14）runner 运行 cargo test --workspace 并实跑 --simple 与 --audit（跳过磁盘或用小尺寸临时文件）。

校验 Apple Silicon 拓扑（P/E 核）正常识别，Linux 专属指标（PSI、Steal、cgroup）全部诚实渲染为 N/A（Audit）或优雅隐藏（Simple），绝不伪报 0.0%。

Job D · 19 发行版矩阵升级：

保留 19 发行版包安装烟测，但汇总表格脚本必须直接消费 report.json（禁止正则解析终端文本），并新增列展示 Topology、Scaling、SC CV% 与 Virt Stack，且在至少 1 个发行版中同时附带 --audit 输出示例供人工审阅。

交付与自检清单（请执行完毕后逐项汇报）
完成上述 7 个 Task 后，请一并输出以下真实结果供终审：

cargo test --workspace 完整通过摘要（含新增的 Golden Fixtures 与 Snapshot 用例列表）；

Task 2 的代码审计结论（明确指出 v1.0.0 中 Xeon 8370C Freq Drop 退化为 N/A 的精确代码原因及修复点）；

本地实跑的 3 份真实终端原文：--simple（88 列）、--audit（88 列）、YABS_WIDTH=50 --simple（50 列窄屏），且需包含 CPU + Mem + Disk（小尺寸）完整输出；

ops/verify_report_contract.py 在本次输出上的校验通过日志。