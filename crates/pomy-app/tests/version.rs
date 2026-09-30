use std::process::Command;

#[test]
fn executable_prints_its_version_without_opening_a_window() {
    let output = Command::new(env!("CARGO_BIN_EXE_pomy"))
        .arg("--version")
        .output()
        .unwrap();

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        format!("pomy {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_lists_the_version_option() {
    let output = Command::new(env!("CARGO_BIN_EXE_pomy"))
        .arg("--help")
        .output()
        .unwrap();

    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("--version"));
    assert!(help.contains("-V"));
}
