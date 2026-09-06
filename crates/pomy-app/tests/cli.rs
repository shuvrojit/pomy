use std::process::Command;

#[test]
fn executable_explains_launch_options_without_opening_a_window() {
    let output = Command::new(env!("CARGO_BIN_EXE_pomy"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("--data-dir"));
    assert!(help.contains("--diagnostics"));
}
