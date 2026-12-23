//! Black-box tests that run the compiled binary.

use std::process::Command;

#[test]
fn prints_its_name_and_version_and_exits_successfully() {
    let output = Command::new(env!("CARGO_BIN_EXE_keylight-matter-bridge"))
        .output()
        .expect("binary runs");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    assert_eq!(
        stdout,
        format!(
            "keylight-matter-bridge {}: bridge not implemented yet\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}
