"""Run one group of native package smoke tests and keep a report per distro."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys


# Keep the established summary order. The Arch group is smaller because its
# images are larger, and the deb group includes the extra Ubuntu Audit run.
DISTROS = (
    ("ubuntu:22.04", "deb", "deb"),
    ("ubuntu:24.04", "deb", "deb"),
    ("ubuntu:26.04", "deb", "deb"),
    ("debian:11", "deb", "deb"),
    ("debian:12", "deb", "deb"),
    ("debian:13", "deb", "apk-arch"),
    ("rockylinux/rockylinux:8", "rpm", "rpm-el"),
    ("rockylinux/rockylinux:9", "rpm", "rpm-el"),
    ("rockylinux/rockylinux:10", "rpm", "rpm-el"),
    ("almalinux:8", "rpm", "rpm-el"),
    ("almalinux:9", "rpm", "rpm-el"),
    ("almalinux:10", "rpm", "rpm-other"),
    ("quay.io/centos/centos:stream9", "rpm", "rpm-other"),
    ("oraclelinux:9", "rpm", "rpm-other"),
    ("amazonlinux:2023", "rpm", "rpm-other"),
    ("fedora:latest", "rpm", "rpm-other"),
    ("opensuse/leap:latest", "rpm", "apk-arch"),
    ("alpine:latest", "apk", "apk-arch"),
    ("archlinux:latest", "arch", "apk-arch"),
)

INSTALL = {
    "deb": "dpkg -i /dist/yabs-ng*_amd64.deb",
    "rpm": "rpm -ivh --nosignature /dist/yabs-ng*.x86_64.rpm",
    "apk": "apk add --no-network --allow-untrusted /dist/yabs-ng*_x86_64.apk",
    "arch": "pacman -U --noconfirm /dist/yabs-ng*-x86_64.pkg.tar.zst",
}

SMOKE = """yabs-ng --version
env_json="$(yabs-ng inspect-env)"
case "$env_json" in
    *'"distro"'*) ;;
    *) echo 'inspect-env missing distro field' >&2; exit 1 ;;
esac
yabs-ng run --simple --offline --skip-disk --skip-mem --cpu-secs 2 --color never --json-out /out/report.json > /out/terminal.txt
if [ "$1" = ubuntu:24.04 ]; then
    yabs-ng run --audit --offline --skip-disk --skip-mem --cpu-secs 2 --color never > /out/audit.txt
    chmod 644 /out/audit.txt
fi
chmod 644 /out/report.json /out/terminal.txt
cat /out/terminal.txt
"""


def slug_for(image: str) -> str:
    return re.sub(r"[^a-zA-Z0-9._-]", "", image.replace("/", "-").replace(":", "-"))


def logged_run(command: list[str], log: Path) -> int:
    with log.open("w", encoding="utf-8") as stream:
        try:
            return subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT, check=False).returncode
        except OSError as error:
            print(error, file=stream)
            return 125


def smoke_distro(image: str, package: str, dist: Path, results: Path) -> int:
    slug = slug_for(image)
    out = results / slug
    out.mkdir(parents=True, exist_ok=True)
    out.chmod(0o777)
    print(f"::group::{image} ({package})", flush=True)
    log = out / "image-pull.log"
    rc = logged_run([sys.executable, str(Path(__file__).with_name("ci_pull_image.py")), image], log)
    stage = "image_pull" if rc else None
    if rc == 0:
        log = out / "container.log"
        rc = logged_run([
            "docker", "run", "--rm", "--pull=never",
            "-v", f"{dist}:/dist:ro", "-v", f"{out}:/out",
            image, "sh", "-eu", "-c", f"{INSTALL[package]}\n{SMOKE}", "smoke", image,
        ], log)
        stage = "container" if rc else None
    print(log.read_text(encoding="utf-8", errors="replace"), end="", flush=True)
    print("::endgroup::", flush=True)
    if rc:
        print(f"::error title=Distro smoke test::{image} {stage} exited with code {rc}", flush=True)
    meta = {"image": image, "pkg": package, "slug": slug, "exit_code": rc, "failed_stage": stage}
    (out / "meta.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    return rc


def run_group(group: str, dist: Path, results: Path) -> int:
    failed = False
    for image, package, assigned in DISTROS:
        if assigned == group and smoke_distro(image, package, dist.resolve(), results.resolve()) != 0:
            failed = True
    return int(failed)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("group", choices=sorted({group for _, _, group in DISTROS}))
    parser.add_argument("dist", type=Path)
    parser.add_argument("results", type=Path)
    args = parser.parse_args()
    return run_group(args.group, args.dist, args.results)


if __name__ == "__main__":
    sys.exit(main())
