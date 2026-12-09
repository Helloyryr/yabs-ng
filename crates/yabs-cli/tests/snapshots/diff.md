# YABS-NG Diff · Compare

## Envelope

| Level | Field | Base | Target |
| --- | --- | --- | --- |
| WARN | disk\_engine | fio (YABS-compat, incompressible) | different disk engine |
| WARN | measurement\_quality | CPU WARN, NET WARN, 2 warnings, 1 watches | CPU WARN, NET WARN, 2 warnings, 1 watches |
| INFO | cpu\_model | ARM Neoverse N2 (Hetzner CAX / Cobalt) | Other processor \| sample |

## Metrics

| Metric | Base | Target | Delta | Status |
| --- | ---: | ---: | ---: | --- |
| CPU Single-Core (pts) | 3800.00 | 3200.00 | -15.79% | regression |
| CPU Multi-Core (pts) | 4920.80 | 4920.80 | +0.00% | ~ noise |
| Mem Read (GB/s) | 42.50 | 42.50 | +0.00% | ~ noise |
| Mem Write (GB/s) | 31.20 | 31.20 | +0.00% | ~ noise |
| Mem Copy (GB/s) | 36.80 | 36.80 | +0.00% | ~ noise |
| Mem DRAM Latency (ns) | 142.50 | 142.50 | +0.00% | ~ noise |
| Disk 4K Read (IOPS) | 51800.00 | 51800.00 | +0.00% | ~ noise |
| Disk 4K Write (IOPS) | 51800.00 | 51800.00 | +0.00% | ~ noise |
| Disk 4K QD1 P99 (ms) | 0.71 | 0.71 | +0.00% | ~ noise |
| Disk 1M Read (MB/s) | 2068.48 | 2068.48 | +0.00% | ~ noise |
| Disk 1M Write (MB/s) | 2068.48 | 2068.48 | +0.00% | ~ noise |
| Net Median RTT (ms) | 78.50 | 78.50 | +0.00% | ~ noise |
| Net Median Down (Mbps) | 335.00 | 335.00 | +0.00% | ~ noise |
| Net Median Up (Mbps) | 520.00 | 520.00 | +0.00% | ~ noise |
| Avg Steal (%) | 1.20 | 1.20 | +0.00% | observed |
| CPU PSI (%) | 18.40 | 18.40 | +0.00% | observed |
| CPU Throttled (%) | 0.00 | 0.00 | +0.00% | observed |
| Freq Drop (%) | 16.20 | 16.20 | +0.00% | observed |
| Sustained P95 Drop (%) | 14.30 | 14.30 | +0.00% | observed |

## Verdict · changed

- Base: Mid-Range (Balanced) · \[WARN\] Contention + Net Congestion (Stability Downgraded) \[CPU B WARN, MEM B PASS, DISK S PASS, NET B WARN\]
- Target: \[WATCH\] Recheck storage \| sample \[CPU B WARN, MEM B PASS, DISK S PASS, NET B WARN\]
