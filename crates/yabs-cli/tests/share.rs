use flate2::read::GzDecoder;
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use yabs_bench::cmd::TempDirGuard;
use yabs_report::style::visible_width;

const ID: &str = "MockShare01";
const URL: &str = "https://yabs-ng.vps-craft.com/s/MockShare01";
const TOKEN: &str = "0123456789012345678901234567890123456789012";

enum Reply {
    Created,
    Disabled,
    RateLimited,
    Failure,
    Hold(Option<mpsc::Sender<()>>),
}

struct Exchange {
    payload: Value,
    held: Duration,
}

struct Mock {
    address: SocketAddr,
    worker: JoinHandle<Exchange>,
}

impl Mock {
    fn start(reply: Reply) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let worker = thread::spawn(move || {
            let start = Instant::now();
            let stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error)
                        if error.kind() == io::ErrorKind::WouldBlock
                            && start.elapsed() < Duration::from_secs(25) =>
                    {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("mock did not receive share request: {error}"),
                }
            };
            read_exchange(stream, reply)
        });
        Self { address, worker }
    }

    fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    fn finish(self) -> Exchange {
        self.worker.join().unwrap()
    }
}

fn read_exchange(mut stream: TcpStream, reply: Reply) -> Exchange {
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    let mut reader = BufReader::new(&mut stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line).unwrap();
    assert_eq!(request_line.trim_end(), "POST /api/v1/reports HTTP/1.1");
    let mut headers = std::collections::HashMap::new();
    loop {
        let mut line = String::new();
        assert!(reader.read_line(&mut line).unwrap() > 0);
        if line == "\r\n" {
            break;
        }
        let (key, value) = line.split_once(':').unwrap();
        headers.insert(key.to_ascii_lowercase(), value.trim().to_owned());
    }
    assert_eq!(headers["content-type"], "application/json");
    assert_eq!(headers["content-encoding"], "gzip");
    let mut bytes = vec![0; headers["content-length"].parse().unwrap()];
    reader.read_exact(&mut bytes).unwrap();
    let payload = serde_json::from_reader(GzDecoder::new(bytes.as_slice())).unwrap();

    let now = Instant::now();
    let (status, body) = match reply {
        Reply::Created => (
            "201 Created",
            json!({
                "id": ID, "url": URL, "json_url": format!("{URL}.json"),
                "delete_token": TOKEN, "expires_at": "2027-01-01T00:00:00Z",
            }),
        ),
        Reply::Disabled => (
            "503 Service Unavailable",
            json!({
                "error": "upload_disabled", "enabled": false, "reason": "Scheduled maintenance",
            }),
        ),
        Reply::RateLimited => (
            "429 Too Many Requests",
            json!({ "error": "rate_limit_exceeded" }),
        ),
        Reply::Failure => ("502 Bad Gateway", json!({ "error": "gateway" })),
        Reply::Hold(request_seen) => {
            if let Some(request_seen) = request_seen {
                request_seen.send(()).unwrap();
            }
            assert_eq!(
                stream.read(&mut [0]).unwrap(),
                0,
                "CLI did not close a hung request"
            );
            return Exchange {
                payload,
                held: now.elapsed(),
            };
        }
    };
    let body = body.to_string();
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ).unwrap();
    Exchange {
        payload,
        held: now.elapsed(),
    }
}

struct Run {
    directory: TempDirGuard,
    manifest: PathBuf,
    probe: TcpListener,
}

impl Run {
    fn new() -> Self {
        let directory = TempDirGuard::new("yabs-share-integration").unwrap();
        let manifest = directory.path().join("loopback.json");
        let probe = TcpListener::bind("127.0.0.1:0").unwrap();
        let probe_port = probe.local_addr().unwrap().port();
        std::fs::write(
            &manifest,
            json!({
                "version": 1,
                "nodes": [{"region": "Local", "provider": "Loopback",
                           "protocol": "tcp_rtt", "host": "127.0.0.1", "port": probe_port}],
            })
            .to_string(),
        )
        .unwrap();
        Self {
            directory,
            manifest,
            probe,
        }
    }

    fn report_path(&self) -> PathBuf {
        self.directory.path().join("private-report.json")
    }

    fn command(&self, width: usize) -> Command {
        let mut command = self.base_command(width);
        command.arg("--net-manifest").arg(&self.manifest);
        command
    }

    fn base_command(&self, width: usize) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_yabs-ng"));
        command
            .current_dir(self.directory.path())
            .env_remove("YABS_SHARE_ENDPOINT")
            .env_remove("YABS_NO_UPLOAD")
            .env_remove("YABS_SHARE")
            .env("LC_ALL", "C.UTF-8")
            .env("YABS_WIDTH", width.to_string())
            .args([
                "run",
                "--skip-mem",
                "--skip-disk",
                "--no-auto-install",
                "--no-html",
                "--threads",
                "1",
                "--cpu-secs",
                "1",
                "--max-duration",
                "25",
                "--color",
                "always",
            ]);
        command
    }

    fn run(&self, mut command: Command, stream_json: bool) -> Output {
        let path = self.report_path();
        let output = command
            .arg("--json-out")
            .arg(if stream_json { Path::new("-") } else { &path })
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", text(&output.stderr));
        output
    }

    fn report(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.report_path()).unwrap()).unwrap()
    }

    fn install_tool(&self, name: &str, script: &str) {
        let path = self.directory.path().join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }

    fn write_manifest(&self, nodes: Value) {
        fs::write(
            &self.manifest,
            json!({"version": 1, "nodes": nodes}).to_string(),
        )
        .unwrap();
    }
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn displayed_text(value: &str) -> String {
    let mut result = String::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            assert_eq!(chars.next(), Some('['));
            for code in chars.by_ref() {
                if code == 'm' {
                    break;
                }
            }
        } else {
            result.push(ch);
        }
    }
    result
}

fn assert_frame(terminal: &str, width: usize) {
    assert!(
        terminal.lines().all(|line| visible_width(line) <= width),
        "{terminal}"
    );
    if width >= 78 {
        let terminal = displayed_text(terminal);
        let frame: Vec<_> = terminal
            .lines()
            .take_while(|line| !line.is_empty())
            .collect();
        assert!(frame[0].starts_with('╭') && frame[0].ends_with('╮'));
        assert!(frame.last().unwrap().starts_with('╰') && frame.last().unwrap().ends_with('╯'));
        assert!(frame.iter().all(|line| visible_width(line) == width));
        assert!(frame[1..frame.len() - 1]
            .iter()
            .all(|line| line.starts_with('│') && line.ends_with('│')));
    }
}

#[test]
fn shares_gzip_by_default_and_keeps_unredacted_local_artifacts() {
    let run = Run::new();
    let html = run.directory.path().join("private-report.html");
    let md = run.directory.path().join("private-report.md");
    for (width, mode, view) in [(50, "--net", "--simple"), (88, "--full", "--audit")] {
        let mock = Mock::start(Reply::Created);
        let mut command = run.command(width);
        command
            .args([mode, view, "--no-redact", "--html-out"])
            .arg(&html)
            .arg("--md-out")
            .arg(&md);
        if width == 50 {
            command.env("YABS_SHARE_ENDPOINT", mock.endpoint());
        } else {
            command
                .env("YABS_SHARE_ENDPOINT", "http://169.254.169.254")
                .args([
                    "--share-endpoint",
                    &format!("{}/api/v1/reports", mock.endpoint()),
                ]);
        }
        let output = run.run(command, false);
        let terminal = text(&output.stdout);
        let share_label = if view == "--audit" {
            "  Share URL         :"
        } else {
            "  Share URL   :"
        };
        assert!(
            terminal.lines().any(|line| line.starts_with(share_label)) && terminal.contains(URL),
            "{terminal}"
        );
        assert!(terminal.contains("Shared copy redacted"));
        assert!(terminal.contains("Unredacted"));
        assert_frame(terminal, width);
        assert!(!terminal.contains(TOKEN) && !text(&output.stderr).contains(TOKEN));
        let files: Vec<_> = fs::read_dir(run.directory.path()).unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "delete-token"))
            .collect();
        assert_eq!(files.len(), if width == 50 { 1 } else { 2 });
        assert!(terminal.contains("Delete token file"));
        assert!(files.iter().any(|path| terminal.contains(path.file_name().unwrap().to_str().unwrap())), "{terminal}");
        for path in files {
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(fs::read_to_string(&path).unwrap(), format!("{TOKEN}\n"));
        }
        let local = run.report();
        assert_eq!(local["envelope"]["redacted"], false);
        let Exchange { payload, .. } = mock.finish();
        assert_eq!(payload["report"]["envelope"]["redacted"], true);
        assert_eq!(payload["report"]["schema_version"], "1.4.0");
        assert_eq!(payload["report"]["suite_revision"], 11);
        assert_eq!(
            payload["report"]["system"]["host"]["hostname"],
            "[REDACTED_HOST]"
        );
        assert_eq!(payload["terminal_view"]["width"], 88);
        assert_eq!(payload["terminal_view"]["version"], 1);
        assert_eq!(
            payload["terminal_view"]["palette"]["ansi16"]
                .as_array()
                .unwrap()
                .len(),
            16
        );
        assert_eq!(payload["terminal_view"]["layout_hint"], "single");
        let snapshot = payload["terminal_view"]["full_ansi"].as_str().unwrap();
        assert!(snapshot.contains("\x1b[1;38;2;"));
        assert_frame(snapshot, 88);
        let json = payload.to_string();
        for key in [
            "hostname",
            "primary_ip",
            "secondary_ip",
            "product_uuid",
            "bios_serial",
        ] {
            if let Some(value) = local["system"]["host"][key]
                .as_str()
                .filter(|value| value.len() > 4)
            {
                assert!(!json.contains(value), "{key} leaked");
            }
        }
        assert!(!json.contains("ARTIFACTS GENERATED") && !json.contains("private-report"));
        assert!(!json.contains(TOKEN) && !local.to_string().contains(TOKEN));
        assert!(!std::fs::read_to_string(&html).unwrap().contains(TOKEN));
        assert!(!std::fs::read_to_string(&md).unwrap().contains(TOKEN));
    }
}

#[test]
fn share_scrubs_url_secrets_but_preserves_local_download_diagnostics() {
    let directory = TempDirGuard::new("yabs-share-diagnostics").unwrap();
    let path = directory.path().join("local-report.json");
    let download_failure = "curl failed for https://host/tool?X-Amz-Signature=SECRET_SIG_123: transfer failed at https://user:pass@host/tool";
    let mut report: Value =
        serde_json::from_str(include_str!("../../../schema/fixtures/linux-kvm.json")).unwrap();
    report["preflight"]["notes"] = json!([download_failure]);
    for redacted in [true, false] {
        let mock = Mock::start(Reply::Created);
        report["envelope"]["redacted"] = redacted.into();
        fs::write(&path, serde_json::to_vec(&report).unwrap()).unwrap();
        let local = fs::read(&path).unwrap();
        let request = json!({
            "budget_ms": 5000,
            "work": {"Share": {
                "endpoint": mock.endpoint(),
                "report": serde_json::from_slice::<Value>(&local).unwrap(),
                "cwd": directory.path(),
                "disk_directory": directory.path(),
                "options": {"width": 88, "color": true, "view": "Audit", "ascii": false},
                "family": "Auto",
                "custom_net_manifest": false
            }}
        });
        let mut worker = Command::new(env!("CARGO_BIN_EXE_yabs-ng"))
            .arg("__benchmark-worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        serde_json::to_writer(worker.stdin.take().unwrap(), &request).unwrap();
        let output = worker.wait_with_output().unwrap();
        assert!(output.status.success());
        assert!(text(&output.stdout).contains(URL));

        let payload = mock.finish().payload;
        let serialized = payload.to_string();
        for secret in ["SECRET_SIG_123", "user:pass"] {
            assert!(
                !serialized.contains(secret),
                "shared report leaked {secret}"
            );
        }
        let shared_note = payload["report"]["preflight"]["notes"][0].as_str().unwrap();
        assert!(shared_note.starts_with("curl failed for [REDACTED_URL]"));
        assert!(shared_note.ends_with("at [REDACTED_URL]"));
        assert!(payload["terminal_view"]["full_ansi"]
            .as_str()
            .unwrap()
            .contains("[REDACTED_URL]"));
        assert_eq!(fs::read(&path).unwrap(), local);
        assert_eq!(report["preflight"]["notes"][0], download_failure);
    }
}

#[test]
fn share_anonymizes_custom_manifest_nodes_in_the_report_and_terminal() {
    let run = Run::new();
    run.write_manifest(json!([
        {"region": "Billing East", "provider": "Office Edge", "protocol": "tcp_rtt", "host": "10.20.30.40", "port": 1},
        {"region": "Billing West", "provider": "Rack Link", "protocol": "tcp_rtt", "host": "speed.internal.test", "port": 1}
    ]));
    let mock = Mock::start(Reply::Created);
    let mut command = run.command(88);
    command.args([
        "--net",
        "--audit",
        "--no-redact",
        "--share-endpoint",
        &mock.endpoint(),
    ]);
    run.run(command, false);
    let local = run.report();
    assert_eq!(local["network"]["nodes"][0]["host"], "10.20.30.40");
    assert_eq!(local["network"]["nodes"][1]["host"], "speed.internal.test");
    assert_eq!(local["network"]["nodes"][0]["region"], "Billing East");
    assert_eq!(local["network"]["nodes"][1]["provider"], "Rack Link");

    let payload = mock.finish().payload;
    let nodes = payload["report"]["network"]["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 2);
    for (index, node) in nodes.iter().enumerate() {
        assert_eq!(node["region"], "Custom");
        assert_eq!(node["provider"], "Custom");
        assert_eq!(node["host"], format!("custom-node-{}", index + 1));
    }
    let terminal = &payload["terminal_view"];
    assert!(terminal["full_ansi"].as_str().unwrap().contains("Custom"));
    assert!(terminal["sections"]
        .as_array()
        .unwrap()
        .iter()
        .any(|section| {
            section["id"] == "network" && section["ansi"].as_str().unwrap().contains("Custom")
        }));
    let serialized = payload.to_string();
    for secret in [
        "10.20.30.40",
        "speed.internal.test",
        "Billing East",
        "Billing West",
        "Office Edge",
        "Rack Link",
    ] {
        assert!(
            !serialized.contains(secret),
            "shared report leaked {secret}"
        );
    }
}

#[test]
fn share_interrupt_reaps_the_worker_and_preserves_committed_json_and_exit_code() {
    let run = Run::new();
    for (signal, expected) in [(libc::SIGINT, 0), (libc::SIGTERM, 2)] {
        let (send, seen) = mpsc::channel();
        let mock = Mock::start(Reply::Hold(Some(send)));
        let mut command = run.command(88);
        command.args([
            "--net",
            "--json-out",
            "-",
            "--share-endpoint",
            &mock.endpoint(),
        ]);
        if expected == 2 {
            run.write_manifest(json!([{
                "region": "Local", "provider": "Mock iperf3",
                "protocol": "iperf3", "host": "127.0.0.1",
                "port": run.probe.local_addr().unwrap().port()
            }]));
            run.install_tool("iperf3", r#"#!/bin/sh
if [ "$1" = --version ]; then
    printf '%s\n' 'iperf 3.21'
else
    printf '%s\n' '{"end":{"sum_sent":{"bits_per_second":420000000,"retransmits":20000},"sum_received":{"bits_per_second":420000000}}}'
fi
"#);
            command
                .arg("--fail-on-downgrade")
                .env("PATH", run.directory.path());
        }
        let path = run.directory.path().join("stdout.json");
        let child = command
            .stdout(File::create(&path).unwrap())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        seen.recv_timeout(Duration::from_secs(25))
            .expect("share POST");
        let committed = fs::read(&path).unwrap();
        let local: Value = serde_json::from_slice(&committed).expect("complete JSON before POST");
        if expected == 2 {
            assert_eq!(local["verdict"]["downgraded"], true);
        }

        let ps = Command::new("/bin/ps")
            .args(["-axo", "pid=,ppid=,pgid="])
            .output()
            .unwrap();
        assert!(ps.status.success());
        let parent = child.id() as i32;
        let workers: Vec<_> = text(&ps.stdout)
            .lines()
            .filter_map(|line| {
                let mut ids = line.split_whitespace().map(|id| id.parse::<i32>().unwrap());
                let (pid, ppid, group) = (ids.next()?, ids.next()?, ids.next()?);
                (ppid == parent).then_some((pid, group))
            })
            .collect();
        let &[(worker, group)] = workers.as_slice() else {
            panic!("expected one share worker, got {workers:?}");
        };
        assert_eq!(worker, group);
        assert_eq!(unsafe { libc::kill(parent, signal) }, 0);
        let output = child.wait_with_output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{}",
            text(&output.stderr)
        );
        assert!(text(&output.stderr).contains("unavailable (upload interrupted)"));
        assert_eq!(fs::read(&path).unwrap(), committed);
        assert_eq!(
            unsafe { libc::kill(-group, 0) },
            -1,
            "share group {group} leaked"
        );
        assert_eq!(io::Error::last_os_error().raw_os_error(), Some(libc::ESRCH));
        assert!(mock.finish().held < Duration::from_secs(2));
    }
}

#[test]
fn offline_and_opt_out_modes_do_not_contact_the_mock() {
    let run = Run::new();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let cases = [
        (
            vec!["--full", "--offline", "--no-upload"],
            Some(("YABS_SHARE", "1")),
            "skipped (--offline)",
        ),
        (
            vec!["--net", "--no-upload"],
            Some(("YABS_NO_UPLOAD", "1")),
            "skipped (--no-upload)",
        ),
        (
            vec!["--net"],
            Some(("YABS_NO_UPLOAD", "1")),
            "skipped (YABS_NO_UPLOAD=1)",
        ),
        (
            vec!["--net"],
            Some(("YABS_SHARE", "0")),
            "skipped (YABS_SHARE=0)",
        ),
        (vec!["--quick"], None, "skipped (offline mode)"),
        (vec!["--audit"], None, "skipped (offline mode)"),
    ];
    for (args, env, expected) in cases {
        let mut command = if args.contains(&"--net") {
            run.command(88)
        } else {
            run.base_command(88)
        };
        command.args(args)
            .env("YABS_SHARE_ENDPOINT", &endpoint)
            .env("YABS_NET_MANIFEST_URL", format!("{endpoint}/mirrors-v1.json"))
            .env_remove("YABS_NO_REMOTE_MANIFEST");
        if let Some((key, value)) = env {
            command.env(key, value);
        }
        let output = run.run(command, true);
        assert!(
            text(&output.stderr).contains(expected),
            "{}",
            text(&output.stderr)
        );
        assert!(serde_json::from_slice::<Value>(&output.stdout)
            .unwrap()
            .get("terminal_view")
            .is_none());
        assert!(
            matches!(listener.accept(), Err(error) if error.kind() == io::ErrorKind::WouldBlock)
        );
    }
}

#[test]
fn server_errors_refusal_and_hanging_request_leave_valid_local_reports() {
    let run = Run::new();
    for (reply, expected) in [
        (
            Reply::Disabled,
            "disabled by server (Scheduled maintenance)",
        ),
        (Reply::RateLimited, "rate limited, HTTP 429"),
        (Reply::Failure, "unavailable (HTTP 502)"),
        (Reply::Hold(None), "unavailable (upload timed out)"),
    ] {
        let hold = matches!(reply, Reply::Hold(_));
        let mock = Mock::start(reply);
        let mut command = run.command(88);
        command.args(["--net", "--share-endpoint", &mock.endpoint()]);
        let output = run.run(command, false);
        assert!(
            text(&output.stdout).contains(expected),
            "{}",
            text(&output.stdout)
        );
        assert_eq!(run.report()["schema_version"], "1.4.0");
        let exchange = mock.finish();
        if hold {
            assert!(
                exchange.held >= Duration::from_secs(4),
                "{:?}",
                exchange.held
            );
            assert!(
                exchange.held <= Duration::from_secs(6),
                "{:?}",
                exchange.held
            );
            println!(
                "Hanging HTTP request closed after {:.3}s",
                exchange.held.as_secs_f64()
            );
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let mut command = run.command(88);
    command.args(["--net", "--share-endpoint", &endpoint]);
    let output = run.run(command, true);
    assert!(
        text(&output.stderr).contains("unavailable (connection refused)"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["schema_version"],
        "1.4.0"
    );
}
