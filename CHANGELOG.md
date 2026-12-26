# 更新日志

## v0.15.1

- 修复抢占型 KVM 上 `prefault_dram` 误撤回透明大页（THP）请求的问题。Linux 改用线程 CPU 时间（`CLOCK_THREAD_CPUTIME_ID`）判断单页首触卡顿，并按工作集大小设置独立的累计墙钟预算，避免宿主机短暂抢占导致后续映射从 2 MiB 大页退化为 4 KiB 小页、DRAM 延迟虚高。
- 当 Read、Write、Copy 实测的 `bandwidth_cv_pct` 最大值达到 20% 或以上时，Simple 和 Audit 视图的 Verdict 备注会显示该值，并提示测试期间可能存在宿主机资源争抢。此提示不影响 MEM 评级和健康状态。

## v0.15.0

报告沿用 Schema 1.4.0，套件修订号保持为 11。Native Index v3 的内核、权重和 `REF_OPS_V3` 标定值保持不变。

### 内存带宽与指针追逐

- Read、Write、Copy 交替运行 7 轮，每项每轮 95 ms。报告各项完整轮次的中位数，并在 `memory.method.bandwidth_cv_pct` 中披露变异系数（CV）。
- 指针追逐连续采样 7 个窗口。采用 4 轮可逆 Feistel 置换顺序建环，保留跨页随机访问，省去大工作集上数千万次随机交换和逐节点整数除法。
- 优先测量可行的 DRAM 目标。目标达到 512 MiB 时按工作集大小和剩余时间追加预算，避免超大 LLC 主机漏测主存。Linux 仅在单次触页长时间停顿或连续多次触页缓慢时撤回透明大页（THP）请求。可用内存为 128–384 MiB 时，工作集仍以 32 MiB 为上限，且不请求 THP。

### CPU 算力分与稳定性遥测

- 对每个内核的切片子窗口做对称截尾，按单核、多核两个阶段分别判断是否存在孤立毛刺。仅当该阶段的原始 IQR ≤ 5%，且截尾后吞吐提升超过 2% 的内核轮次占比 ≤ 25% 时，才对算力分去噪。持续限流或超售导致的普遍降速按实测吞吐计分，不补分。
- CV、IQR、P95 floor 和 Steal 均保留原始波动。`Confidence` 分档综合考虑 CV、IQR 和持续吞吐下限的跌幅，区分孤立的单核毛刺与持续抖动。

### 空闲基线与本机负载归因

- Idle PSI 改取 3 个连续 200 ms 窗口的中位数，同步从 `/proc/stat` 采集客户机自身的 CPU 忙碌率（`stability.idle_cpu_busy_pct`）。结合负载、Steal 和 cgroup 限流交叉判断，避免仅凭空闲时的高 PSI 误报 `Local background load`。

## v0.14.1

- 分别追踪可达 iperf3 节点的最高 TCP 重传率与严重拥塞节点。Verdict 的 WARN、WATCH 和 NOTE 标明来源区域与提供商（如 `on EU-West (Leaseweb)`）。分享上传时，报告和终端视图中的自定义节点标签一并脱敏。
- 修复内存测试预算不超过 32 MiB 时指针追逐档位显示重复的问题。将 2 MiB 及以上的中间 LLC 档位按整 MiB 对齐并去重。
- 修复单次 RTT 采样时的浮点负零问题，JSON 中的 `jitter_ms` 现在输出 `0.0`。

## v0.14.0

- 新增 `ops/manifest_health.py` 和 `manifest-health.yml`，每 6 小时通过 ESnet iperf3 控制协议握手巡检已发布的镜像。分别记录 IPv4、IPv6 可达性和端口忙率，连续两次不可用时告警。
- Linux 自动安装 iperf3 前先检查 root 或免密 sudo 权限。Debian 和 Ubuntu 需要安装带守护进程的包时，先确认能完成非交互预配置，避免在无法安装时仍耗费数十秒更新 APT 索引。
- 可用内存为 128–384 MiB 时，内存测试工作集上限为 32 MiB，不主动请求透明大页。双向均达到 50 Mbps 的健康小带宽链路在 50–100 Mbps 区间评为 C 级。本机后台负载已触发 Warning 时，不再重复显示同义 Watch。
- 强化 `aarch64-linux-smoke`，校验 Native v3 的 NEON / NEON+DotProd 派发、8 个内核和 6 项子分。补充 cgroup v1 严格 CPU 配额、`noexec` 临时目录回退和 256 MiB 受限容器的回归检查。

## v0.13.1

- 磁盘测试因慢盘、空间不足或低内存缩容至 256 MiB 及以下时，报告注明实际大小、缩容原因及宿主缓存对大块吞吐的潜在影响。
- 区分本机后台负载与宿主机 CPU 争抢。空闲 PSI 可测时，结合实时压力判断一分钟平均负载，避免连续测试时因上轮负载残留而误报。
- 结合 TCP 估算重传率、双向吞吐和传输完成情况，区分可能的出口限速与严重拥塞或丢包。
- Ubuntu CI 在更新 APT 索引前清理微软第三方源，避免该源偶发的 HTTP 403 中断测试。

## v0.13.0

- Native Index v3 使用 8 个内核，新增 INT8 矩阵乘加与图像卷积。整数、浮点和 AI 子分按 50/30/20 加权几何平均，采用四台跨架构真机联合标定。报告保留 Schema 1.4.0，CPU 测试套件修订号为 11。
- Linux ARM64 新增 Neoverse V3、N3 型号识别。
- Geekbench 6.7.2 直接从 CLI 标准输出读取单核、多核分数和公开结果链接。CLI 与 CI 共用官方包的 SHA-256 清单。
- 慢盘优先等待 `io_uring` 请求排空，排空失败时回退到 `native-direct-mt`。
- 双栈主机分别通过 IPv4 和 IPv6 测试 Cloudflare，区域测速仅覆盖单栈时在报告中注明。
- HTML 报告将四张 CPU 指标卡置于内核明细表之前，88 列终端优化磁盘表格的数字精度与留白。
- CI 覆盖 22 个发行版镜像，其中 CentOS 7、Ubuntu 20.04 和 Debian 10 离线验证本地包安装、启动脚本和磁盘兜底。

## v0.9.0

- Linux CI 覆盖 Ubuntu、Alpine 全模块和 1 核、256 MiB 受限容器，增加原生 ARM64 Linux 运行检查。
- 内置 HTTPS 测速支持欧洲和北美备源，按来源保留单向结果。每周巡检公共 HTTP(S) 和 iperf3 节点。
- 终端、HTML/SVG 和 Markdown 对齐截断状态、耗时和缺测说明。磁盘直接 I/O 被拒绝时安全切换到缓冲模式，缓冲结果仅供诊断。

## v0.8.3

- Audit 视图与 Full 工作负载分离。收紧短窗口降频、持续吞吐中位数和突发抖动的判定。
- 修复窄终端 Verdict 边框与遥测排版，并改进 cgroup CPU 控制器和默认出口网卡探测。

## v0.8.2

- 提供 `yabs-ng diff`，支持终端、Markdown 和 JSON、评分口径兼容检查及回归门禁。
- 引入实测锚点和历史报告夹具，加固原生安装包、签名和跨发行版 CI。

## v0.8.0 工程里程碑

- 收紧 CPU、内存和磁盘计量口径，完善 macOS 和 ARM64 探测及遥测。
- 固化 Simple 与 Audit 双视图，采用有状态的缺测值报告可用性和采样置信度。
