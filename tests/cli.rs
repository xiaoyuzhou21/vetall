use std::io::Write;
use std::process::{Command, Stdio};

fn vetall() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_vetall"));
    // 指向空目录，保证子工具“未安装”路径可测、不受本机环境影响
    c.env("VETALL_BIN_DIR", "/nonexistent-vetall-test");
    c.env("PATH", "/nonexistent-vetall-test");
    c.env("HOME", "/nonexistent-vetall-test");
    c
}

#[test]
fn help_is_chinese_by_default_and_english_on_switch() {
    let out = vetall().arg("help").output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("一检通") && s.contains("unpack") && s.contains("pipefit 独立"));
    let out = vetall().args(["--lang", "en", "help"]).output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("unified entry"));
}

#[test]
fn missing_subtool_exits_2_with_install_hint() {
    let out = vetall()
        .args(["unpack", "--json", "x.zip"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let s = String::from_utf8_lossy(&out.stderr);
    assert!(
        s.contains("未安装") && s.contains("cargo install unpackvet"),
        "{s}"
    );
}

#[test]
fn list_json_shape() {
    let out = vetall().args(["list", "--json"]).output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(
        s.contains("\"tool\":\"vetall\"")
            && s.contains("\"id\":\"unpack\"")
            && s.contains("\"featured\":true")
    );
    assert!(!s.contains("pipefit"));
}

#[test]
fn install_print_is_dry_run() {
    let out = vetall()
        .args(["install", "--print", "unpack"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("cargo install unpackvet"));
}

#[test]
fn forwards_args_and_exit_code_to_installed_tool() {
    // 造一个假的 unpackvet，验证转发与退出码透传
    let dir = std::env::temp_dir().join(format!("vetall-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        let fake = dir.join("unpackvet");
        std::fs::write(&fake, "#!/bin/sh\necho \"fake-unpackvet:$*\"\nexit 1\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_vetall"))
            .env("VETALL_BIN_DIR", &dir)
            .args(["unpack", "check", "a.zip", "--json", "--lang", "en"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stdout).contains("fake-unpackvet:check a.zip --json --lang en"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_initialize_list_and_missing_call() {
    let mut child = vetall()
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{}}}}"#
        )
        .unwrap();
        writeln!(
            stdin,
            r#"{{"jsonrpc":"2.0","method":"notifications/initialized"}}"#
        )
        .unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"tools/list"}}"#).unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{{"name":"vet_unpack","arguments":{{"args":["--json","x.zip"]}}}}}}"#).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(s.contains("\"name\":\"vetall\""), "{s}");
    assert!(
        s.contains("vet_unpack") && s.contains("vetall_doctor"),
        "{s}"
    );
    assert!(
        s.contains("未安装") && s.contains("\"isError\":true"),
        "{s}"
    );
}

#[test]
fn mcp_large_chinese_output_truncates_without_crashing() {
    // 子工具输出 >64KB 中文时截断必须按字符边界，不能 panic 把 MCP 服务器带崩
    let dir = std::env::temp_dir().join(format!("vetall-test-big-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        let fake = dir.join("unpackvet");
        std::fs::write(&fake, "#!/bin/sh\ni=0; while [ $i -lt 30000 ]; do printf '中文体检'; i=$((i+1)); done; echo; exit 0\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_vetall"))
            .env("VETALL_BIN_DIR", &dir)
            .arg("mcp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        {
            let stdin = child.stdin.as_mut().unwrap();
            writeln!(stdin, r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"vet_unpack","arguments":{{"args":["check","x.zip"]}}}}}}"#).unwrap();
        }
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        let s = String::from_utf8_lossy(&out.stdout);
        assert!(s.contains("exit_code=0") && s.contains("截断"), "len={}", s.len());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn non_executable_subtool_file_is_not_installed() {
    // 同名文件存在但不可执行：doctor 不能报已安装，转发应走未安装路径（退出码 2 + 安装提示）
    let dir = std::env::temp_dir().join(format!("vetall-test-noexec-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    #[cfg(unix)]
    {
        let fake = dir.join("unpackvet");
        std::fs::write(&fake, "not a program\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o644)).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_vetall"))
            .env("VETALL_BIN_DIR", &dir)
            .env("PATH", "/nonexistent-vetall-test")
            .env("HOME", "/nonexistent-vetall-test")
            .args(["doctor", "--json"])
            .output()
            .unwrap();
        let s = String::from_utf8_lossy(&out.stdout);
        assert!(s.contains("\"id\":\"unpack\",\"bin\":\"unpackvet\",\"featured\":true,\"installed\":false"), "{s}");
        let out = Command::new(env!("CARGO_BIN_EXE_vetall"))
            .env("VETALL_BIN_DIR", &dir)
            .env("PATH", "/nonexistent-vetall-test")
            .env("HOME", "/nonexistent-vetall-test")
            .args(["unpack", "check", "x.zip"])
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains("未安装"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mcp_deep_nesting_does_not_crash_server() {
    let mut child = vetall()
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        let deep = format!(
            "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":{}{}}}",
            "[".repeat(100_000),
            "]".repeat(100_000)
        );
        writeln!(stdin, "{deep}").unwrap();
        writeln!(stdin, r#"{{"jsonrpc":"2.0","id":2,"method":"ping"}}"#).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "status={:?}", out.status);
    assert!(String::from_utf8_lossy(&out.stdout).contains("\"id\":2"));
}
