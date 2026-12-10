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

Host identifiers, private addresses, tenant cgroup paths and private filesystem
paths are masked. Measurement values, workload provenance and historical
Verdicts are retained. The 1 CPU / 256 MiB hostile capture starts with 0.8.1,
when that CI job was introduced.
