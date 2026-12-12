# Historical report captures

| Files | Source |
| --- | --- |
| v080-ubuntu, v080-alpine | [CI 48225167601](https://github.com/Helloyryr/yabs-ng/actions/runs/48225167601), linux-full-reports artifact 16247693160 |
| v080-arm64 | Revision 8 rebuilt from 3e46abc, native ARM64 musl in offline Ubuntu, four disk workloads |
| v080-macos | Local Apple M4 Pro Audit, 0.8.0-dev |
| v081-ubuntu, v081-alpine | [CI 48267953614](https://github.com/Helloyryr/yabs-ng/actions/runs/48267953614), linux-full-reports artifact 16267710499 |
| v081-arm64 | Local native Linux ARM64 musl, Ubuntu container on Apple M4 Pro |
| v081-macos | Local native macOS Audit on Apple M4 Pro, aa099cd |
| v081-hostile | [CI 48267953614](https://github.com/Helloyryr/yabs-ng/actions/runs/48267953614), hostile-constraints-reports artifact 16267635124 |
| v083-ubuntu | [CI 48464049279](https://github.com/Helloyryr/yabs-ng/actions/runs/48464049279), Ubuntu 24.04 package smoke report from the v0.8.3 release commit |
| v090-macos | Released v0.9.0 built from its Git tag, local offline Audit on Apple M4 Pro with a 32 MiB disk workload |
| v091-tmpfs | v0.9.1-dev Linux disk-safety run, a 640 MiB tmpfs capped a requested 2048 MiB workload at 320 MiB |
| v092-alpine-scalar | Released v0.9.2 x86_64 musl package smoke in an emulated Alpine container, Scalar CPU, disk skipped |
| v092-http-no-iperf | Released v0.9.2 on macOS with no iperf3 on PATH, successful loopback HTTP transfers and an unavailable iperf3 transfer |

The older Schema 1.1 report in `schema/fixtures/legacy-v1-1.json` is also
replayed through current terminal, HTML, Markdown and diff readers.

Host identifiers, private addresses, tenant cgroup paths and private filesystem
paths are masked. Measurement values, workload provenance and historical
Verdicts are retained. The 1 CPU / 256 MiB hostile capture starts with 0.8.1,
when that CI job was introduced.
