# Measured reference runs

The index records the processor, report path, captured run provenance and
current expected grading. Test cases replay the report through the scoring
engine and compare CPU grade, tier, profile, CPU health and the highest
measured subsystem health.

The 512 MiB reference is a real run of a Linux ARM64 container on a temporary
volume. The cgroup block throttles were 20 MiB/s write and 200 random read IOPS.
The tool observed roughly 25 MB/s and 202 IOPS, classified the device as slow
and selected a 128 MiB Audit file. The high-PSI reference is an observed
contention case from the historical Ubuntu job.

The archived Xeon Gold 5218 screenshot audit supplies a partial PSI and
sustained-floor observation in the observations directory. The full-report
index counts only captures with a complete report. The host-steal threshold
also has focused simulated coverage in the CPU scoring fixtures.
