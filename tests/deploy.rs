//! Runs the deployment against a server that only exists in a folder.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use tempfile::TempDir;

/// Stand-ins for the programs that would reach a server or change this machine. `RUNS`
/// names the binary that starts there, any other one ends at once.
const PROGRAMS: [(&str, &str); 6] = [
    (
        "ssh",
        r#"[ "$1 $2" = "-o BatchMode=yes" ] || exit 9; shift 3; eval "$*""#,
    ),
    (
        "cargo",
        r#"case "$*" in *aarch64-unknown-linux-musl*) ;; *) exit 9 ;; esac
folder=target/aarch64-unknown-linux-musl/release
mkdir -p "$folder"; echo built > "$folder/keylight-matter-bridge""#,
    ),
    ("avahi-browse", "exit 9"),
    ("sleep", "exit 0"),
    (
        "sudo",
        r#"[ "$1" = "-n" ] || exit 9; shift; case "$1" in tee) cat > "$ROOT/unit" ;; *) "$@" ;; esac"#,
    ),
    (
        "systemctl",
        r#"echo "$1" >> "$ROOT/calls"
[ "$1" != is-active ] || [ "$(readlink "$ROOT/bin/keylight-matter-bridge")" = "$RUNS" ]"#,
    ),
];

struct Server {
    folder: TempDir,
}

impl Server {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        for (name, script) in PROGRAMS {
            let program = folder.path().join(name);
            fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::create_dir(folder.path().join("root")).unwrap();
        let checkout = folder.path().join("checkout/deploy");
        fs::create_dir_all(&checkout).unwrap();
        for file in fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/deploy")).unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), checkout.join(file.file_name())).unwrap();
        }
        let server = Self { folder };
        fs::write(
            server.folder.path().join("checkout/.gitignore"),
            "/target\n",
        )
        .unwrap();
        server.git(&["init", "--quiet"]);
        server.git(&["add", "."]);
        server.git(&["commit", "--quiet", "--message", "test"]);
        server
    }

    /// Runs git in the checkout that gets deployed, without the settings of this machine.
    fn git(&self, arguments: &[&str]) -> String {
        let output = Command::new("git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
            .args(arguments)
            .current_dir(self.folder.path().join("checkout"))
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    /// The name under which the deployed commit is installed.
    fn candidate(&self) -> String {
        let revision = self.git(&["rev-parse", "HEAD"]);
        format!("keylight-matter-bridge-{}", &revision[..7])
    }

    fn root(&self) -> PathBuf {
        self.folder.path().join("root")
    }

    fn deploy(&self, runs: &str) -> Output {
        let path = std::env::var("PATH").unwrap();
        Command::new("bash")
            .arg(self.folder.path().join("checkout/deploy/deploy.sh"))
            .env_remove("GIT_DIR")
            .arg("server.example")
            .arg(self.root())
            .env("PATH", format!("{}:{path}", self.folder.path().display()))
            .env("ROOT", self.root())
            .env("RUNS", runs)
            .output()
            .unwrap()
    }

    fn current(&self) -> PathBuf {
        fs::read_link(self.root().join("bin/keylight-matter-bridge")).unwrap()
    }
}

#[test]
fn a_deployment_starts_the_new_binary_as_a_service() {
    let server = Server::new();

    let output = server.deploy(&server.candidate());

    assert!(output.status.success(), "{output:?}");
    assert_eq!(server.current(), Path::new(&server.candidate()));
    let installed = server.root().join("bin").join(server.candidate());
    assert_eq!(fs::read_to_string(installed).unwrap(), "built\n");
    let unit = fs::read_to_string(server.root().join("unit")).unwrap();
    let root = server.root().display().to_string();
    assert!(unit.contains(&format!("ExecStart={root}/bin/keylight-matter-bridge\n")));
    assert!(!unit.contains('@'), "{unit}");
    let calls = fs::read_to_string(server.root().join("calls")).unwrap();
    assert_eq!(calls, "daemon-reload\nrestart\nis-active\nenable\n");
}

#[test]
fn a_binary_that_does_not_run_is_replaced_by_the_previous_one() {
    let server = Server::new();
    let link = server.root().join("bin/keylight-matter-bridge");
    fs::create_dir(server.root().join("bin")).unwrap();
    std::os::unix::fs::symlink("keylight-matter-bridge-old", link).unwrap();

    let output = server.deploy("keylight-matter-bridge-old");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(server.current(), Path::new("keylight-matter-bridge-old"));
    let log = String::from_utf8(output.stderr).unwrap();
    assert!(log.contains("does not run"), "{log}");
    assert!(
        log.contains("keylight-matter-bridge-old is running again"),
        "{log}"
    );
}

#[test]
fn uncommitted_changes_are_not_deployed() {
    let server = Server::new();
    let unit = "checkout/deploy/keylight-matter-bridge.service";
    fs::write(server.folder.path().join(unit), "changed").unwrap();

    let output = server.deploy(&server.candidate());

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fs::read_dir(server.root()).unwrap().count(), 0);
}
