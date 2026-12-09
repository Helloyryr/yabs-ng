# Workspace architecture

Arrows point from a crate to a direct workspace dependency.

~~~mermaid
graph LR
  cli[yabs-cli] --> core[yabs-core]
  cli --> bench[yabs-bench]
  cli --> pal[yabs-pal]
  cli --> telemetry[yabs-telemetry]
  cli --> scoring[yabs-scoring]
  cli --> report[yabs-report]
  cli --> privacy[yabs-privacy]
  cli --> supply[yabs-supplychain]
  bench --> core
  bench --> pal
  bench --> telemetry
  bench --> supply
  telemetry --> core
  telemetry --> pal
  pal --> core
  scoring --> core
  report --> core
  privacy --> core
~~~

| Crate | Responsibility | Boundary |
| --- | --- | --- |
| yabs-cli | Command parsing, execution budgets, supervised workers and report delivery | Coordinates policy and the selected engines. Measurement code belongs in the engine. |
| yabs-core | Shared model, units, report serialization and pure comparison | Depends on no workspace crate or machine state. |
| yabs-pal | Host fingerprints, resource limits, affinity, pages and OS probes | Linux procfs and sysfs live behind this layer. |
| yabs-bench | CPU, memory, disk and explicit network workloads | Uses PAL for host facts and telemetry for observation. Direct benchmark syscalls belong to the workload implementation. |
| yabs-telemetry | Sampling, counter deltas and window statistics | Uses typed observations from PAL. Scoring stays outside the sampler. |
| yabs-scoring | Grade, profile, health and Verdict from typed measurements | Pure functions and no OS or I/O calls. |
| yabs-report | Terminal, Markdown and HTML presentation | Renders the model and preserves its measurement semantics. |
| yabs-privacy | Redaction of identifiers and report fields | Preserves measurements and validation. |
| yabs-supplychain | Component manifest and digest/signature verification | Applies artifact trust policy independently of benchmark scoring. |

The CLI inventories the host, builds a preflight plan, runs supervised
phases, evaluates the assembled report and applies privacy controls before
publication. Diff reads complete reports and runs pure comparison before
rendering. Ordinary rendering remains independent of host probes.

The Linux and Darwin fingerprints use native sources. The generic fallback
uses portable facts where available and tags Linux-only metrics as unsupported.
Linux parsers remain independently testable against fixture roots.
