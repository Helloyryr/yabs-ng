#![cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]

use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use yabs_bench::cmd::TempDirGuard;
use yabs_supplychain::verify::compute_file_sha256;

struct HttpArtifact {
    url: String,
    requests: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl HttpArtifact {
    fn new(status: &str, body: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let status = status.to_owned();
        let url = format!("http://{}/iperf3", listener.local_addr().unwrap());
        listener.set_nonblocking(true).unwrap();
        let requests = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let count = requests.clone();
        let done = stop.clone();
        let worker = thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                let Ok((mut stream, _)) = listener.accept() else {
                    thread::sleep(Duration::from_millis(5));
                    continue;
                };
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                stream
                    .set_write_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 0) && line != "\r\n" {
                    line.clear();
                }
                count.fetch_add(1, Ordering::Relaxed);
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        Self {
            url,
            requests,
            stop,
            worker: Some(worker),
        }
    }

    fn requests(&self) -> usize {
        self.requests.load(Ordering::Relaxed)
    }
}

impl Drop for HttpArtifact {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.worker.take().unwrap().join().unwrap();
    }
}

struct Fixture {
    directory: TempDirGuard,
    tmp: PathBuf,
    marker: PathBuf,
    manager_marker: PathBuf,
    manifest: PathBuf,
    binary: PathBuf,
    sha256: String,
    _peer: TcpListener,
}

impl Fixture {
    fn new() -> Self {
        let directory = TempDirGuard::new("yabs-static-iperf3-test").unwrap();
        let tmp = directory.path().join("tmp");
        fs::create_dir(&tmp).unwrap();
        let marker = directory.path().join("executed");
        let manager_marker = directory.path().join("package-manager-called");
        let manifest = directory.path().join("network.json");
        let binary = directory.path().join("static-fixture");
        let compiled = Command::new("cc")
            .args(["-O2", "-static", "-no-pie", "-o"])
            .arg(&binary)
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/mock_iperf3.c"))
            .output()
            .unwrap();
        assert!(compiled.status.success(), "{compiled:?}");
        let sha256 = compute_file_sha256(&binary).unwrap();
        let peer = TcpListener::bind("127.0.0.1:0").unwrap();
        fs::write(
            &manifest,
            json!({"version": 1, "nodes": [{
                "region": "Loopback", "provider": "Fixture", "protocol": "iperf3",
                "host": "127.0.0.1", "port": peer.local_addr().unwrap().port(),
            }]})
            .to_string(),
        )
        .unwrap();
        for name in [
            "apt-get",
            "yum",
            "dnf",
            "apk",
            "pacman",
            "zypper",
            "systemctl",
        ] {
            let script = directory.path().join(name);
            fs::write(
                &script,
                "#!/bin/sh\nprintf called > \"$YABS_TEST_MANAGER_MARKER\"\nexit 1\n",
            )
            .unwrap();
            fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        }
        Self {
            directory,
            tmp,
            marker,
            manager_marker,
            manifest,
            binary,
            sha256,
            _peer: peer,
        }
    }

    fn serve(&self) -> HttpArtifact {
        HttpArtifact::new("200 OK", fs::read(&self.binary).unwrap())
    }

    fn command(&self, server: &HttpArtifact) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_yabs-ng"));
        command
            .current_dir(self.directory.path())
            .env("PATH", self.directory.path())
            .env("TMPDIR", &self.tmp)
            .env("YABS_IPERF3_URL", &server.url)
            .env("YABS_IPERF3_SHA256", &self.sha256)
            .env("YABS_TEST_IPERF3_MARKER", &self.marker)
            .env("YABS_TEST_MANAGER_MARKER", &self.manager_marker)
            .env_remove("YABS_NO_AUTO_INSTALL")
            .env_remove("YABS_TEST_IPERF3_PAUSE")
            .args([
                "run",
                "--no-upload",
                "--skip-disk",
                "--skip-mem",
                "--cpu-secs",
                "2",
                "--no-md",
                "--no-html",
                "--json-out",
                "-",
            ]);
        command
    }

    fn online(&self, server: &HttpArtifact) -> Command {
        let mut command = self.command(server);
        command
            .args(["--net", "--net-manifest"])
            .arg(&self.manifest);
        command
    }

    fn assert_clean(&self) {
        assert!(self.tmp.read_dir().unwrap().next().is_none());
        assert!(!self.manager_marker.exists(), "a system tool was called");
    }
}

fn report(output: Output) -> Value {
    assert!(output.status.success(), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn fetches_pinned_static_iperf3_and_uses_it_for_both_transfers() {
    let fixture = Fixture::new();
    let server = fixture.serve();
    let report = report(
        fixture
            .online(&server)
            .arg("--fetch-tools")
            .output()
            .unwrap(),
    );
    assert_eq!(server.requests(), 1);
    assert_eq!(
        report["envelope"]["external_tools"],
        json!([{
            "name": "iperf3", "source": "fetched-static", "verified": true, "sha256": fixture.sha256,
        }])
    );
    let network = &report["network"];
    assert!(network["note"]
        .as_str()
        .unwrap()
        .contains(&fixture.sha256[..12]));
    assert_eq!(network["nodes"][0]["engine"], "iperf3");
    assert_eq!(network["manifest_source"], "custom");
    assert_eq!(network["nodes"][0]["ip_family"], "ipv4");
    assert_eq!(network["nodes"][0]["send_mbps"], 420.0);
    assert_eq!(network["nodes"][0]["recv_mbps"], 420.0);
    let execution = fs::read_to_string(&fixture.marker).unwrap();
    let mut fields = execution.lines();
    let fetched = Path::new(fields.next().unwrap());
    assert!(fetched.starts_with(&fixture.tmp));
    assert_eq!(fields.next(), Some("700"));
    assert!(!fetched.parent().unwrap().exists());
    fixture.assert_clean();
}

#[test]
fn rejects_mismatches_even_with_opt_out_and_blocks_missing_pins_before_request() {
    let fixture = Fixture::new();
    let server = fixture.serve();
    for (expected, requests, reason) in [
        (None, 0, "unverified download blocked"),
        (Some("0".repeat(64)), 1, "SHA256 mismatch"),
    ] {
        let mut command = fixture.online(&server);
        command.arg("--fetch-tools");
        match expected {
            Some(expected) => {
                command
                    .env("YABS_IPERF3_SHA256", expected)
                    .arg("--allow-unverified-download");
            }
            None => {
                command.env_remove("YABS_IPERF3_SHA256");
            }
        }
        let result = report(command.output().unwrap());
        assert!(result["network"]["note"].as_str().unwrap().contains(reason));
        assert_eq!(result["envelope"]["external_tools"], json!([]));
        assert_eq!(server.requests(), requests);
        assert!(!fixture.marker.exists());
        fixture.assert_clean();
    }
}

#[test]
fn explicitly_unpinned_tool_still_has_a_recorded_hash() {
    let fixture = Fixture::new();
    let server = fixture.serve();
    let result = report(
        fixture
            .online(&server)
            .args(["--fetch-tools", "--allow-unverified-download"])
            .env_remove("YABS_IPERF3_SHA256")
            .output()
            .unwrap(),
    );
    assert_eq!(server.requests(), 1);
    let tool = &result["envelope"]["external_tools"][0];
    assert_eq!(tool["source"], "fetched-static");
    assert_eq!(tool["sha256"], fixture.sha256);
    assert_eq!(tool["verified"], false);
    fixture.assert_clean();
}

#[test]
fn absent_release_asset_respects_the_package_install_opt_out() {
    let fixture = Fixture::new();
    let server = HttpArtifact::new("404 Not Found", Vec::new());
    let result = report(
        fixture
            .online(&server)
            .args(["--fetch-tools", "--no-auto-install"])
            .output()
            .unwrap(),
    );
    let note = result["network"]["note"].as_str().unwrap();
    assert!(
        note.contains("configured asset was absent") && note.contains("auto-install disabled"),
        "{note}"
    );
    assert_eq!(server.requests(), 1);
    assert!(!fixture.marker.exists());
    fixture.assert_clean();
}

#[test]
fn offline_no_fetch_and_existing_path_tool_make_zero_requests() {
    let fixture = Fixture::new();
    let server = fixture.serve();
    let conflict = fixture
        .command(&server)
        .args(["--offline", "--fetch-tools"])
        .output()
        .unwrap();
    assert_eq!(conflict.status.code(), Some(2));
    let offline = report(fixture.command(&server).arg("--offline").output().unwrap());
    assert_eq!(offline["network"]["offline_skipped"], true);
    let no_fetch = report(
        fixture
            .online(&server)
            .arg("--no-auto-install")
            .output()
            .unwrap(),
    );
    assert!(no_fetch["envelope"]["external_tools"]
        .as_array()
        .unwrap()
        .iter()
        .all(|tool| tool["source"] != "fetched-static"));
    fs::copy(&fixture.binary, fixture.directory.path().join("iperf3")).unwrap();
    let installed = report(
        fixture
            .online(&server)
            .arg("--fetch-tools")
            .output()
            .unwrap(),
    );
    assert_eq!(
        installed["envelope"]["external_tools"][0]["source"],
        "local-path"
    );
    assert_eq!(server.requests(), 0);
    fixture.assert_clean();
}

#[test]
fn signal_during_version_probe_reaps_binary_and_removes_private_directory() {
    for signal in [libc::SIGINT, libc::SIGTERM] {
        let fixture = Fixture::new();
        let server = fixture.serve();
        let mut child = fixture
            .online(&server)
            .arg("--fetch-tools")
            .env("YABS_TEST_IPERF3_PAUSE", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let execution = loop {
            if let Ok(execution) = fs::read_to_string(&fixture.marker) {
                if execution.lines().count() == 3 {
                    break execution;
                }
            }
            if Instant::now() >= deadline || child.try_wait().unwrap().is_some() {
                let _ = child.kill();
                let _ = child.wait();
                panic!("static version probe did not start");
            }
            thread::sleep(Duration::from_millis(10));
        };
        let directory = Path::new(execution.lines().next().unwrap())
            .parent()
            .unwrap();
        assert_eq!(
            fs::metadata(directory).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let probe_pid: i32 = execution.lines().nth(2).unwrap().parse().unwrap();
        assert_eq!(unsafe { libc::kill(child.id() as i32, signal) }, 0);
        assert_eq!(child.wait().unwrap().code(), Some(128 + signal));
        assert_eq!(unsafe { libc::kill(probe_pid, 0) }, -1);
        assert_eq!(
            std::io::Error::last_os_error().raw_os_error(),
            Some(libc::ESRCH)
        );
        assert_eq!(server.requests(), 1);
        fixture.assert_clean();
    }
}
