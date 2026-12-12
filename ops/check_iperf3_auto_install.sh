#!/bin/sh
# Use a local Linux yabs-ng binary and disposable, native-architecture containers.
set -eu

if [ "$#" -ne 1 ]; then
    printf 'Usage: %s /path/to/linux/yabs-ng\n' "$0" >&2
    exit 2
fi
case "$1" in /*) binary=$1 ;; *) binary="$PWD/$1" ;; esac
test -x "$binary"
ubuntu_image="${YABS_UBUNTU_IMAGE:-ubuntu:24.04}"
alpine_image="${YABS_ALPINE_IMAGE:-alpine:latest}"
work=$(mktemp -d)
network="yabs-iperf-test-$$"
server="$network-server"
cleanup() {
    docker rm -f "$server" >/dev/null 2>&1 || :
    docker network rm "$network" >/dev/null 2>&1 || :
    rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
chmod 755 "$work"
mkdir "$work/out"
chmod 777 "$work/out"
cp "$(dirname "$0")/../run.sh" "$work/run.sh"

cat > "$work/server.py" <<'PY'
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        data = b"x" * (512 * 1024)
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_POST(self):
        self.rfile.read(int(self.headers["Content-Length"]))
        self.send_response(204)
        self.end_headers()

ThreadingHTTPServer(("0.0.0.0", 8080), Handler).serve_forever()
PY
cat > "$work/net.json" <<EOF_NET
{"version":1,"nodes":[
  {"region":"HTTP","provider":"Local HTTP","protocol":"http","url":"http://$server:8080/","upload_url":"http://$server:8080/","ipv4":true},
  {"region":"Regional","provider":"Local iperf3","protocol":"iperf3","host":"$server","port":5201,"ipv4":true}
]}
EOF_NET

# Keep the client image free of iperf3, but optionally warm its APT indexes
# once for slow mirrors. The installer still refreshes and validates them.
mkdir "$work/apt-lists"
if [ "${YABS_PREWARM_APT:-0}" = 1 ]; then
    docker run --rm -v "$work/apt-lists:/var/lib/apt/lists" "$ubuntu_image" \
        timeout 150 apt-get update -qq -o APT::Update::Error-Mode=any
fi

docker network create "$network" >/dev/null
docker run --detach --rm --name "$server" --network "$network" \
    -v "$work/server.py:/server.py:ro" python:3.12-alpine \
    sh -eu -c 'apk add --no-cache iperf3 >/dev/null; iperf3 -s & exec python /server.py' >/dev/null
for attempt in $(seq 1 60); do
    if docker exec "$server" python -c 'from urllib.request import urlopen; urlopen("http://127.0.0.1:8080", timeout=1).close()' 2>/dev/null; then
        break
    fi
    if [ "$attempt" -eq 60 ]; then
        docker logs "$server"
        exit 1
    fi
    sleep 1
done

digest=$(python3 - "$binary" <<'PY'
import hashlib
import sys
with open(sys.argv[1], "rb") as binary:
    print(hashlib.sha256(binary.read()).hexdigest())
PY
)
for distro in ubuntu alpine; do
    set --
    case "$distro" in
        ubuntu) image=$ubuntu_image; set -- -v "$work/apt-lists:/var/lib/apt/lists" ;;
        alpine) image=$alpine_image ;;
    esac
    printf '\n%s\n' "$image"
    if ! docker run --rm --network "$network" -e "BIN_SHA=$digest" -e "DISTRO=$distro" \
        -v "$binary:/cli/yabs-ng:ro" -v "$work:/test:ro" -v "$work/out:/out" \
        "$@" "$image" sh -eu -c '
            if command -v iperf3 >/dev/null; then exit 1; fi
            set -- --skip-disk --skip-mem --cpu-secs 1 --no-upload --net-manifest /test/net.json \
                --color never --no-html --no-md --json-out /out/result.json
            case "$DISTRO" in
                ubuntu) /cli/yabs-ng run --net "$@" ;;
                alpine) sh /test/run.sh --offline-bin /cli/yabs-ng --sha256 "$BIN_SHA" --full "$@" ;;
            esac >/out/terminal.txt
            command -v iperf3
            iperf3 --version | head -1
            if [ "$DISTRO" = ubuntu ] && dpkg-query -W iperf3 >/dev/null 2>&1; then
                debconf-show iperf3 | grep "iperf3/start_daemon: false"
            fi
            for cmdline in /proc/[0-9]*/cmdline; do
                if tr "\000" " " <"$cmdline" 2>/dev/null | grep -Eq "^([^ ]*/)?iperf3 (-s|--server)( |$)"; then
                    printf "Unexpected iperf3 server: %s\n" "$cmdline" >&2
                    exit 1
                fi
            done
            if awk '\''$2 ~ /:1451$/ && $4 == "0A" { found = 1 } END { exit !found }'\'' /proc/net/tcp /proc/net/tcp6; then
                printf "Unexpected TCP listener on port 5201\n" >&2
                exit 1
            fi
            if command -v systemctl >/dev/null && systemctl --root=/ is-enabled iperf3.service 2>/dev/null; then
                printf "Unexpected enabled iperf3 service\n" >&2
                exit 1
            fi
            for link in /etc/rc?.d/S*iperf3 /etc/runlevels/*/iperf3 /etc/systemd/system/*.wants/iperf3.service; do
                test ! -e "$link"
            done
            printf "No iperf3 daemon, TCP 5201 listener or boot enablement\n"
        '; then
        cat "$work/out/terminal.txt" >&2
        exit 1
    fi
    grep 'Net-Hybrid' "$work/out/terminal.txt"
    grep 'source: auto-installed' "$work/out/terminal.txt"
    python3 - "$work/out/result.json" <<'PY'
import json
import sys
from pathlib import Path

report = json.loads(Path(sys.argv[1]).read_text())
assert report["schema_version"] == "1.4.0" and report["suite_revision"] == 10
assert any(tool["name"] == "iperf3" and tool["source"] == "package-manager"
           for tool in report["envelope"]["external_tools"])
assert {node["engine"] for node in report["network"]["nodes"]} >= {"http", "iperf3"}
node = next(node for node in report["network"]["nodes"] if node["engine"] == "iperf3")
assert node["send_mbps"] > 0 and node["recv_mbps"] > 0, node
print("Schema 1.4.0 / Suite 9 · HTTP + iperf3 · two-way throughput · package-manager provenance")
PY
done

cat > "$work/apt-mock" <<'APT'
#!/bin/sh
printf '%s\n' "$*" >>/out/apt.calls
if [ "${SCENARIO:-}" = short-full ]; then exec sleep 90; fi
exit 9
APT
chmod 755 "$work/apt-mock"
for scenario in offline disabled env-disabled rtt-only failed nonroot short-full; do
    printf '\nMock %s\n' "$scenario"
    rm -f "$work/out/apt.calls"
    network_mode=$network
    user=0
    if [ "$scenario" = offline ]; then
        network_mode=none
    elif [ "$scenario" = nonroot ]; then
        user=1000:1000
    fi
    rm -f "$work/out/mock.json" "$work/out/mock.txt"
    docker run --rm --network "$network_mode" --user "$user" -w /out -e "SCENARIO=$scenario" \
        -v "$binary:/cli/yabs-ng:ro" -v "$work:/test:ro" -v "$work/out:/out" \
        -v "$work/apt-mock:/usr/bin/apt-get:ro" "$ubuntu_image" sh -eu -c '
            set -- --net --net-manifest /test/net.json
            case "$SCENARIO" in
                offline) set -- --full --offline ;;
                disabled) set -- "$@" --no-auto-install ;;
                env-disabled) export YABS_NO_AUTO_INSTALL=1 ;;
                rtt-only) set -- "$@" --rtt-only ;;
            esac
            if [ "$SCENARIO" = short-full ]; then
                set -- "$@" --full --max-duration 45 --force-native-disk --disk-dir /tmp --disk-size 4 --threads 1
            else
                set -- "$@" --skip-disk --cpu-secs 1
            fi
            /cli/yabs-ng run "$@" --skip-mem --no-upload --color never \
                --no-html --no-md --json-out /out/mock.json >/out/mock.txt
            if command -v iperf3 >/dev/null; then exit 1; fi
        '
    case "$scenario" in
        failed) grep 'update -qq' "$work/out/apt.calls"; grep 'apt-get update failed' "$work/out/mock.txt" ;;
        *) test ! -e "$work/out/apt.calls" ;;
    esac
    if [ "$scenario" = short-full ]; then
        python3 - "$work/out/mock.json" <<'PY'
import json
import sys
from pathlib import Path

report = json.loads(Path(sys.argv[1]).read_text())
stages = {entry["stage"]: entry for entry in report["timings"]["stages"]}
assert stages["cpu"]["state"] == "completed", stages
assert report["cpu"]["single_core_score"] > 0 and report["cpu"]["multi_core_score"] > 0
assert stages["disk"]["elapsed_ms"] > 0, stages
assert "not enough wall-clock budget" in report["network"]["note"], report["network"]
PY
    fi
    case "$scenario" in
        disabled|env-disabled|failed|nonroot) grep 'Net-HTTP(S)' "$work/out/mock.txt"; grep 'auto-install' "$work/out/mock.txt" ;;
    esac
    printf 'PASS %s\n' "$scenario"
done
