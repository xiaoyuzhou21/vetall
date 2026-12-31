//! vetall（一检通）— *vet 体检工具族的统一入口。
//!
//! 形态：单二进制多子命令分发器 + 单 MCP 服务器 + 单 Skill 包，零依赖。
//! 诚实标注依赖：vetall 本身不内嵌各工具的检查逻辑，它调用你已安装的
//! sendvet / unpackvet / svgvet / mojivet / allowvet / ingestvet /
//! receiptvet / probevet / ctxscrub 二进制（coursevet 为 Skill 型工具）。
//! 没装的子工具会明确报错（退出码 2）并给出安装命令，绝不假装检查过。
//! pipefit 独立发展，不并入本入口。
//!
//! vetall is a dispatcher, not a reimplementation: it forwards to the
//! installed *vet binaries and passes their exit codes through unchanged
//! (0 = ok, 1 = findings, 2 = the check did not run).

use std::env;
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Copy)]
struct Tool {
    /// 子命令短名，如 `vetall unpack`
    id: &'static str,
    /// 实际调用的二进制名
    bin: &'static str,
    /// crates.io 包名（None = 非 cargo 安装）
    krate: Option<&'static str>,
    zh: &'static str,
    en: &'static str,
    /// 是否主推
    featured: bool,
}

const TOOLS: &[Tool] = &[
    Tool { id: "unpack", bin: "unpackvet", krate: Some("unpackvet"), featured: true,
        zh: "解压前体检 ZIP/TAR：路径穿越、链接逃逸、解压炸弹、RTLO 伪装、GBK 乱码",
        en: "Vet ZIP/TAR before extracting: traversal, link escape, zip bombs, RTLO spoofing, GBK mojibake" },
    Tool { id: "send", bin: "sendvet", krate: Some("sendvet"), featured: false,
        zh: "发送 Office 文件前查隐藏内容：隐藏表、批注、修订、演讲者备注、外部连接",
        en: "Check docx/xlsx/pptx for hidden content before sending" },
    Tool { id: "svg", bin: "svgvet", krate: Some("svgvet"), featured: false,
        zh: "AI 生成的 SVG 入库前体检：安全 + 质量双轴，只报不改",
        en: "Vet AI-generated SVG (security + quality) before it enters your repo" },
    Tool { id: "moji", bin: "mojivet", krate: Some("mojivet"), featured: false,
        zh: "中文 CSV 进 Excel 前：GBK 乱码修复、长数字防损坏、公式注入审计",
        en: "Vet Chinese CSV before Excel: mojibake, long-number damage, formula injection" },
    Tool { id: "allow", bin: "allowvet", krate: Some("allowvet"), featured: false,
        zh: "信任 agent 权限放行规则前：危险命令语料模拟 Claude Code / Codex / Cursor 规则",
        en: "Audit agent allowlist rules against a dangerous-command corpus" },
    Tool { id: "ingest", bin: "ingestvet", krate: Some("ingestvet"), featured: false,
        zh: "文件喂给 agent 前：确定性打包 JSONL + 回执，包含/排除/丢失都登记",
        en: "Deterministic pack + receipt before feeding files to an agent" },
    Tool { id: "receipt", bin: "receiptvet", krate: Some("receiptvet"), featured: false,
        zh: "确定性回执账本 + 来源授权：状态由账目推导，未覆盖项强制登记",
        en: "Deterministic receipt ledger + provenance authorization" },
    Tool { id: "probe", bin: "probevet", krate: Some("probevet"), featured: false,
        zh: "有界探针执行：并行跑外部命令，超时/进程组击杀/输出上限/总预算",
        en: "Bounded probe execution: timeouts, process-group kill, output caps, budget" },
    Tool { id: "ctx", bin: "ctxscrub", krate: Some("ctxscrub"), featured: false,
        zh: "跨框架上下文治理：来源 schema、写入闸门、可撤销账本级联失效",
        en: "Cross-framework context governance: provenance, write gate, revocable ledger" },
    Tool { id: "course", bin: "coursevet", krate: None, featured: false,
        zh: "航向体检 Skill：治上下文污染/方向钻牛角尖/假成功（Skill 型，无独立二进制时走技能安装）",
        en: "Course-check skill: context hygiene, stop-loss pivoting, anti-false-success" },
];

fn find_tool(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|t| t.id == name || t.bin == name)
}

#[derive(Clone, Copy, PartialEq)]
enum Lang {
    Zh,
    En,
}

fn detect_lang(args: &[String]) -> (Lang, Vec<String>) {
    let mut lang = match env::var("VETALL_LANG").unwrap_or_default().as_str() {
        "en" | "EN" | "english" => Lang::En,
        _ => Lang::Zh,
    };
    // 只消费子命令之前的语言开关；转发给子工具的参数必须原样保留，
    // 子工具自己的 --lang（如 unpackvet/sendvet/mojivet）不能被入口吞掉。
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--lang" if i + 1 < args.len() => {
                lang = if args[i + 1].starts_with("en") { Lang::En } else { Lang::Zh };
                i += 2;
            }
            a if a.starts_with("--lang=") => {
                lang = if a["--lang=".len()..].starts_with("en") { Lang::En } else { Lang::Zh };
                i += 1;
            }
            "--en" => { lang = Lang::En; i += 1; }
            "--zh" => { lang = Lang::Zh; i += 1; }
            _ => break,
        }
    }
    let mut rest: Vec<String> = args[i..].to_vec();
    // 入口子命令（非转发）仍允许把语言开关写在子命令之后，如 vetall doctor --lang en
    let entry = matches!(
        rest.first().map(|s| s.as_str()),
        None | Some("help" | "--help" | "-h" | "version" | "--version" | "-V"
            | "list" | "doctor" | "install" | "mcp" | "skill")
    );
    if entry && rest.len() > 1 {
        let mut kept = vec![rest[0].clone()];
        let mut j = 1;
        while j < rest.len() {
            match rest[j].as_str() {
                "--lang" if j + 1 < rest.len() => {
                    lang = if rest[j + 1].starts_with("en") { Lang::En } else { Lang::Zh };
                    j += 2;
                }
                a if a.starts_with("--lang=") => {
                    lang = if a["--lang=".len()..].starts_with("en") { Lang::En } else { Lang::Zh };
                    j += 1;
                }
                "--en" => { lang = Lang::En; j += 1; }
                "--zh" => { lang = Lang::Zh; j += 1; }
                a => { kept.push(a.to_string()); j += 1; }
            }
        }
        rest = kept;
    }
    (lang, rest)
}

/// 在 PATH 与 ~/.cargo/bin 中找二进制。
fn locate(bin: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) {
        format!("{bin}.exe")
    } else {
        bin.to_string()
    };
    let mut dirs: Vec<PathBuf> =
        env::split_paths(&env::var_os("PATH").unwrap_or_default()).collect();
    if let Some(home) = env::var_os("HOME").or_else(|| env::var_os("USERPROFILE")) {
        dirs.push(PathBuf::from(home).join(".cargo").join("bin"));
    }
    // VETALL_BIN_DIR：测试/便携部署时优先从这里找子工具
    if let Some(d) = env::var_os("VETALL_BIN_DIR") {
        dirs.insert(0, PathBuf::from(d));
    }
    for d in dirs {
        let p = d.join(&exe);
        if is_executable(&p) {
            return Some(p);
        }
    }
    None
}

/// 文件存在不等于能跑：不可执行的同名文件（如下载残留、权限丢失）
/// 不能让 doctor 报“已安装”、install 跳过补装，转发时才 Permission denied。
fn is_executable(p: &std::path::Path) -> bool {
    if !p.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        if let Ok(c) = std::ffi::CString::new(p.as_os_str().as_bytes()) {
            extern "C" {
                fn access(path: *const std::ffi::c_char, mode: i32) -> i32;
            }
            // X_OK = 1：按当前用户实际权限判断，而非只看任意执行位
            return unsafe { access(c.as_ptr(), 1) } == 0;
        }
        false
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn tool_version(path: &PathBuf) -> Option<String> {
    let out = run_capture(path, &["--version".to_string()], Duration::from_secs(5))?;
    let first = out.0.lines().next().unwrap_or("").trim().to_string();
    if first.is_empty() {
        None
    } else {
        Some(first)
    }
}

/// 捕获式运行（MCP / doctor 用），带超时与输出上限。返回 (stdout, stderr, exit_code)。
fn run_capture(
    path: &PathBuf,
    args: &[String],
    timeout: Duration,
) -> Option<(String, String, i32)> {
    let mut child = Command::new(path)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let mut so = child.stdout.take()?;
    let mut se = child.stderr.take()?;
    // 有界读取：只保留前 128KB，其余继续排空丢弃，避免子工具大输出
    // 把内存吃满或因管道写满而死锁到超时。
    fn drain<R: Read>(mut r: R) -> Vec<u8> {
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match r.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if kept.len() < 131072 {
                        let take = n.min(131072 - kept.len());
                        kept.extend_from_slice(&buf[..take]);
                    }
                }
            }
        }
        kept
    }
    let t_out = std::thread::spawn(move || drain(so));
    let t_err = std::thread::spawn(move || drain(se));
    let deadline = std::time::Instant::now() + timeout;
    let code = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.code().unwrap_or(2),
            Ok(None) => {
                if std::time::Instant::now() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break 124;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break 2,
        }
    };
    let cap = |b: Vec<u8>| {
        let s = String::from_utf8_lossy(&b).into_owned();
        if s.len() > 65536 {
            // 按字符边界回退截断：直接切字节会在中文多字节中间 panic
            let mut end = 65536;
            while !s.is_char_boundary(end) {
                end -= 1;
            }
            format!("{}…[截断 truncated]", &s[..end])
        } else {
            s
        }
    };
    Some((
        cap(t_out.join().unwrap_or_default()),
        cap(t_err.join().unwrap_or_default()),
        code,
    ))
}

fn install_hint(t: &Tool, lang: Lang) -> String {
    match (t.krate, lang) {
        (Some(k), Lang::Zh) => format!("安装：cargo install {k}  或到 https://github.com/xiaoyuzhou21/{k}/releases 下载预编译包；也可运行 vetall install {}", t.id),
        (Some(k), Lang::En) => format!("Install: cargo install {k}  or grab a prebuilt binary from https://github.com/xiaoyuzhou21/{k}/releases ; or run: vetall install {}", t.id),
        (None, Lang::Zh) => "这是 Skill 型工具：npx skills add xiaoyuzhou21/coursevet（或见 https://github.com/xiaoyuzhou21/coursevet）".to_string(),
        (None, Lang::En) => "Skill-type tool: npx skills add xiaoyuzhou21/coursevet (see https://github.com/xiaoyuzhou21/coursevet)".to_string(),
    }
}

fn print_help(lang: Lang) {
    match lang {
        Lang::Zh => {
            println!("vetall（一检通）v{VERSION} — *vet 体检工具族的统一入口");
            println!("一个命令跑全部体检：单二进制多子命令 + 单 MCP 服务器 + 单 Skill，零依赖，中文默认。");
            println!();
            println!("用法：vetall [--lang zh|en] <子命令> [参数...]");
            println!();
            println!(
                "体检子命令（参数原样转发给对应工具，退出码原样透传 0=通过 1=有发现 2=没跑成）："
            );
            for t in TOOLS {
                let star = if t.featured { "★主推 " } else { "      " };
                println!("  {star}vetall {:<8} ({}) {}", t.id, t.bin, t.zh);
            }
            println!();
            println!("入口子命令：");
            println!("  vetall list [--json]      列出全部子工具与安装状态");
            println!("  vetall doctor [--json]    体检本机：哪些子工具已装、版本多少、缺的怎么装");
            println!("  vetall install [子工具...] 用 cargo 安装子工具（无参数=全装；--print 只打印命令）");
            println!(
                "  vetall mcp                启动 MCP 服务器（stdio），一个服务器聚合全部子工具"
            );
            println!(
                "  vetall skill [install [目录]]  打印/安装 vetall 的 Agent Skill（SKILL.md）"
            );
            println!("  vetall version            版本");
            println!();
            println!("诚实标注依赖：vetall 不内嵌各工具的检查逻辑，它调用已安装的 *vet 二进制；");
            println!("没装的子工具会以退出码 2 明确报错并给出安装命令，绝不假装检查过。");
            println!("pipefit 独立发展，不并入本入口。unpackvet 为主推工具，仍可独立使用。");
            println!("英文界面：vetall --lang en help（或 VETALL_LANG=en）。");
        }
        Lang::En => {
            println!("vetall v{VERSION} — unified entry for the *vet preflight family");
            println!("One command for every preflight check: one binary, one MCP server, one skill. Zero dependencies.");
            println!();
            println!("Usage: vetall [--lang zh|en] <subcommand> [args...]");
            println!();
            println!("Check subcommands (args and exit codes forwarded unchanged: 0=ok 1=findings 2=did not run):");
            for t in TOOLS {
                let star = if t.featured { "★ " } else { "  " };
                println!("  {star}vetall {:<8} ({}) {}", t.id, t.bin, t.en);
            }
            println!();
            println!("Entry subcommands:");
            println!("  vetall list [--json]      List all sub-tools and install status");
            println!("  vetall doctor [--json]    Check which sub-tools are installed, versions, how to install missing ones");
            println!("  vetall install [tool...]  cargo-install sub-tools (no args = all; --print = dry run)");
            println!("  vetall mcp                Start the aggregated MCP server (stdio)");
            println!(
                "  vetall skill [install [dir]]  Print / install the vetall Agent Skill (SKILL.md)"
            );
            println!("  vetall version            Version");
            println!();
            println!("Honest dependency note: vetall does not embed the checkers; it calls the installed");
            println!("*vet binaries. A missing sub-tool fails loudly with exit code 2 plus install instructions.");
            println!("pipefit stays independent and is not part of this entry. unpackvet is featured and also standalone.");
        }
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn list_json(with_versions: bool) -> String {
    let mut items = Vec::new();
    for t in TOOLS {
        let path = locate(t.bin);
        let installed = path.is_some();
        let version = if with_versions {
            path.as_ref().and_then(tool_version).unwrap_or_default()
        } else {
            String::new()
        };
        items.push(format!(
            "{{\"id\":\"{}\",\"bin\":\"{}\",\"featured\":{},\"installed\":{},\"path\":\"{}\",\"version\":\"{}\",\"zh\":\"{}\",\"en\":\"{}\",\"install\":\"{}\"}}",
            t.id, t.bin, t.featured, installed,
            json_escape(&path.map(|p| p.display().to_string()).unwrap_or_default()),
            json_escape(&version), json_escape(t.zh), json_escape(t.en),
            json_escape(&install_hint(t, Lang::Zh)),
        ));
    }
    format!(
        "{{\"tool\":\"vetall\",\"version\":\"{VERSION}\",\"tools\":[{}]}}",
        items.join(",")
    )
}

fn cmd_list(lang: Lang, json: bool, doctor: bool) -> i32 {
    if json {
        println!("{}", list_json(doctor));
        return 0;
    }
    let mut missing = 0;
    for t in TOOLS {
        let path = locate(t.bin);
        let desc = if lang == Lang::Zh { t.zh } else { t.en };
        let star = if t.featured { "★" } else { " " };
        match &path {
            Some(p) => {
                let v = if doctor {
                    tool_version(p).unwrap_or_default()
                } else {
                    String::new()
                };
                println!("{star} ✓ {:<8} {:<12} {} {}", t.id, t.bin, v, desc);
            }
            None => {
                missing += 1;
                let not = if lang == Lang::Zh {
                    "未安装"
                } else {
                    "not installed"
                };
                println!("{star} ✗ {:<8} {:<12} [{}] {}", t.id, t.bin, not, desc);
                if doctor {
                    println!("      {}", install_hint(t, lang));
                }
            }
        }
    }
    if doctor {
        println!();
        if missing == 0 {
            println!(
                "{}",
                if lang == Lang::Zh {
                    "全部子工具已就绪。"
                } else {
                    "All sub-tools are ready."
                }
            );
        } else if lang == Lang::Zh {
            println!("缺 {missing} 个子工具。运行 vetall install 可一键补齐（需 cargo），或按上面提示逐个装。");
        } else {
            println!("{missing} sub-tool(s) missing. Run `vetall install` (needs cargo) or follow the hints above.");
        }
    }
    0
}

fn cmd_forward(t: &Tool, args: &[String], lang: Lang) -> i32 {
    match locate(t.bin) {
        Some(path) => {
            let status = Command::new(&path).args(args).status();
            match status {
                Ok(s) => s.code().unwrap_or(2),
                Err(e) => {
                    eprintln!(
                        "vetall: {} {}: {e}",
                        if lang == Lang::Zh {
                            "启动失败"
                        } else {
                            "failed to launch"
                        },
                        t.bin
                    );
                    2
                }
            }
        }
        None => {
            if lang == Lang::Zh {
                eprintln!(
                    "vetall: 子工具 {}（{}）未安装，检查没有运行——不要把这当成“安全”。",
                    t.id, t.bin
                );
            } else {
                eprintln!("vetall: sub-tool {} ({}) is not installed; the check did NOT run — do not treat this as safe.", t.id, t.bin);
            }
            eprintln!("{}", install_hint(t, lang));
            2
        }
    }
}

fn cmd_install(names: &[String], lang: Lang) -> i32 {
    let print_only = names.iter().any(|a| a == "--print");
    let wanted: Vec<&Tool> = if names.iter().all(|a| a == "--print") {
        TOOLS.iter().collect()
    } else {
        let mut v = Vec::new();
        for n in names.iter().filter(|a| *a != "--print") {
            match find_tool(n) {
                Some(t) => v.push(t),
                None => {
                    eprintln!(
                        "vetall: {} {n}",
                        if lang == Lang::Zh {
                            "未知子工具"
                        } else {
                            "unknown sub-tool"
                        }
                    );
                    return 2;
                }
            }
        }
        v
    };
    let mut failed = 0;
    for t in wanted {
        match t.krate {
            Some(k) => {
                if locate(t.bin).is_some() && !print_only {
                    println!(
                        "✓ {} {}",
                        t.bin,
                        if lang == Lang::Zh {
                            "已安装，跳过"
                        } else {
                            "already installed, skipping"
                        }
                    );
                    continue;
                }
                println!("cargo install {k}");
                if print_only {
                    continue;
                }
                match Command::new("cargo").args(["install", k]).status() {
                    Ok(s) if s.success() => println!(
                        "✓ {k} {}",
                        if lang == Lang::Zh {
                            "安装完成"
                        } else {
                            "installed"
                        }
                    ),
                    _ => {
                        failed += 1;
                        eprintln!(
                            "✗ {k} {}",
                            if lang == Lang::Zh {
                                "安装失败（需要 Rust 工具链 cargo；或到 GitHub Releases 下预编译包）"
                            } else {
                                "install failed (needs cargo, or grab a prebuilt binary from GitHub Releases)"
                            }
                        );
                    }
                }
            }
            None => println!("{}", install_hint(t, lang)),
        }
    }
    if failed > 0 {
        1
    } else {
        0
    }
}

const SKILL_MD: &str = include_str!("../skills/vetall/SKILL.md");

fn cmd_skill(args: &[String], lang: Lang) -> i32 {
    if args.first().map(|s| s.as_str()) == Some("install") {
        let base = args.get(1).map(PathBuf::from).unwrap_or_else(|| {
            let home = env::var_os("HOME")
                .or_else(|| env::var_os("USERPROFILE"))
                .unwrap_or_default();
            PathBuf::from(home).join(".agents").join("skills")
        });
        let dir = base.join("vetall");
        match std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(dir.join("SKILL.md"), SKILL_MD))
        {
            Ok(_) => {
                println!(
                    "✓ {} {}",
                    if lang == Lang::Zh {
                        "Skill 已安装到"
                    } else {
                        "Skill installed to"
                    },
                    dir.display()
                );
                0
            }
            Err(e) => {
                eprintln!("vetall: {e}");
                2
            }
        }
    } else {
        print!("{SKILL_MD}");
        0
    }
}

// ---------- MCP 服务器（stdio, JSON-RPC 2.0, 零依赖手写 JSON） ----------

/// 极简 JSON 值（只够 MCP 用）。
#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Obj(pairs) = self {
            pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else {
            None
        }
    }
    fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self {
            Some(s)
        } else {
            None
        }
    }
    fn render(&self) -> String {
        match self {
            Json::Null => "null".into(),
            Json::Bool(b) => b.to_string(),
            Json::Num(n) => {
                if n.fract() == 0.0 {
                    format!("{}", *n as i64)
                } else {
                    n.to_string()
                }
            }
            Json::Str(s) => format!("\"{}\"", json_escape(s)),
            Json::Arr(a) => format!(
                "[{}]",
                a.iter().map(|v| v.render()).collect::<Vec<_>>().join(",")
            ),
            Json::Obj(p) => format!(
                "{{{}}}",
                p.iter()
                    .map(|(k, v)| format!("\"{}\":{}", json_escape(k), v.render()))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
        }
    }
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    depth: usize,
}
impl<'a> Parser<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn parse(&mut self) -> Option<Json> {
        self.ws();
        // 限深：恶意/损坏的深层嵌套 JSON 不能把 MCP 服务器栈溢出打崩
        if matches!(self.b.get(self.i), Some(b'{') | Some(b'[')) {
            if self.depth >= 128 {
                return None;
            }
            self.depth += 1;
            let v = self.parse_value();
            self.depth -= 1;
            return v;
        }
        self.parse_value()
    }
    fn parse_value(&mut self) -> Option<Json> {
        self.ws();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut pairs = Vec::new();
                loop {
                    self.ws();
                    if self.b.get(self.i) == Some(&b'}') {
                        self.i += 1;
                        break;
                    }
                    let key = match self.parse()? {
                        Json::Str(s) => s,
                        _ => return None,
                    };
                    self.ws();
                    if self.b.get(self.i) != Some(&b':') {
                        return None;
                    }
                    self.i += 1;
                    let val = self.parse()?;
                    pairs.push((key, val));
                    self.ws();
                    if self.b.get(self.i) == Some(&b',') {
                        self.i += 1;
                    }
                }
                Some(Json::Obj(pairs))
            }
            b'[' => {
                self.i += 1;
                let mut items = Vec::new();
                loop {
                    self.ws();
                    if self.b.get(self.i) == Some(&b']') {
                        self.i += 1;
                        break;
                    }
                    items.push(self.parse()?);
                    self.ws();
                    if self.b.get(self.i) == Some(&b',') {
                        self.i += 1;
                    }
                }
                Some(Json::Arr(items))
            }
            b'"' => {
                self.i += 1;
                let mut s = String::new();
                while self.i < self.b.len() {
                    let c = self.b[self.i];
                    self.i += 1;
                    match c {
                        b'"' => return Some(Json::Str(s)),
                        b'\\' => {
                            let e = *self.b.get(self.i)?;
                            self.i += 1;
                            match e {
                                b'n' => s.push('\n'),
                                b't' => s.push('\t'),
                                b'r' => s.push('\r'),
                                b'b' => s.push('\u{8}'),
                                b'f' => s.push('\u{c}'),
                                b'u' => {
                                    let hex = std::str::from_utf8(self.b.get(self.i..self.i + 4)?)
                                        .ok()?;
                                    let mut code = u32::from_str_radix(hex, 16).ok()?;
                                    self.i += 4;
                                    if (0xD800..0xDC00).contains(&code) {
                                        // 代理对
                                        if self.b.get(self.i..self.i + 2) == Some(b"\\u") {
                                            let hex2 = std::str::from_utf8(
                                                self.b.get(self.i + 2..self.i + 6)?,
                                            )
                                            .ok()?;
                                            let lo = u32::from_str_radix(hex2, 16).ok()?;
                                            code = 0x10000
                                                + ((code - 0xD800) << 10)
                                                + (lo.wrapping_sub(0xDC00));
                                            self.i += 6;
                                        }
                                    }
                                    s.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                                }
                                other => s.push(other as char),
                            }
                        }
                        _ => {
                            // UTF-8 多字节：回退一格按 char 读
                            let start = self.i - 1;
                            let rest = std::str::from_utf8(&self.b[start..]).ok()?;
                            let ch = rest.chars().next()?;
                            s.push(ch);
                            self.i = start + ch.len_utf8();
                        }
                    }
                }
                None
            }
            b't' => {
                self.i += 4;
                Some(Json::Bool(true))
            }
            b'f' => {
                self.i += 5;
                Some(Json::Bool(false))
            }
            b'n' => {
                self.i += 4;
                Some(Json::Null)
            }
            _ => {
                let start = self.i;
                while self.i < self.b.len()
                    && matches!(
                        self.b[self.i],
                        b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
                    )
                {
                    self.i += 1;
                }
                std::str::from_utf8(&self.b[start..self.i])
                    .ok()?
                    .parse::<f64>()
                    .ok()
                    .map(Json::Num)
            }
        }
    }
}

fn parse_json(s: &str) -> Option<Json> {
    Parser {
        b: s.as_bytes(),
        i: 0,
        depth: 0,
    }
    .parse()
}

fn mcp_tools() -> Json {
    let mut tools = vec![
        Json::Obj(vec![
            ("name".into(), Json::Str("vetall_list".into())),
            ("description".into(), Json::Str("列出 vetall 统一入口的全部子工具与安装状态 / List all vetall sub-tools and install status".into())),
            ("inputSchema".into(), Json::Obj(vec![
                ("type".into(), Json::Str("object".into())),
                ("properties".into(), Json::Obj(vec![])),
            ])),
        ]),
        Json::Obj(vec![
            ("name".into(), Json::Str("vetall_doctor".into())),
            ("description".into(), Json::Str("体检本机子工具安装与版本，缺失时给出安装命令 / Doctor: installed sub-tools, versions, install hints".into())),
            ("inputSchema".into(), Json::Obj(vec![
                ("type".into(), Json::Str("object".into())),
                ("properties".into(), Json::Obj(vec![])),
            ])),
        ]),
    ];
    for t in TOOLS {
        tools.push(Json::Obj(vec![
            ("name".into(), Json::Str(format!("vet_{}", t.id))),
            ("description".into(), Json::Str(format!("{}（{}）/ {}。参数 args 原样转发给 {}，如 [\"check\",\"file.zip\",\"--json\"]；退出码 0=通过 1=有发现 2=没跑成（未安装时明确报错）。",
                t.zh, t.bin, t.en, t.bin))),
            ("inputSchema".into(), Json::Obj(vec![
                ("type".into(), Json::Str("object".into())),
                ("properties".into(), Json::Obj(vec![
                    ("args".into(), Json::Obj(vec![
                        ("type".into(), Json::Str("array".into())),
                        ("items".into(), Json::Obj(vec![("type".into(), Json::Str("string".into()))])),
                        ("description".into(), Json::Str(format!("转发给 {} 的命令行参数 / CLI args forwarded to {}", t.bin, t.bin))),
                    ])),
                ])),
            ])),
        ]));
    }
    Json::Arr(tools)
}

fn mcp_call(name: &str, arguments: Option<&Json>) -> (String, bool) {
    // 返回 (文本, is_error)
    if name == "vetall_list" {
        return (list_json(false), false);
    }
    if name == "vetall_doctor" {
        return (list_json(true), false);
    }
    let Some(id) = name.strip_prefix("vet_") else {
        return (format!("未知工具 unknown tool: {name}"), true);
    };
    let Some(t) = find_tool(id) else {
        return (format!("未知子工具 unknown sub-tool: {id}"), true);
    };
    // args 形状不对就明确报错，绝不静默丢参数后假装按原样转发过
    let args: Vec<String> = match arguments.and_then(|a| a.get("args")) {
        None => Vec::new(),
        Some(Json::Arr(items)) => {
            let mut v = Vec::with_capacity(items.len());
            for it in items {
                match it.as_str() {
                    Some(s) => v.push(s.to_string()),
                    None => {
                        return (
                            "参数错误：args 必须是字符串数组 / args must be an array of strings"
                                .to_string(),
                            true,
                        )
                    }
                }
            }
            v
        }
        Some(_) => {
            return (
                "参数错误：args 必须是字符串数组 / args must be an array of strings".to_string(),
                true,
            )
        }
    };
    match locate(t.bin) {
        None => (
            format!(
                "子工具 {}（{}）未安装，检查没有运行，不要当成安全。\n{}",
                t.id,
                t.bin,
                install_hint(t, Lang::Zh)
            ),
            true,
        ),
        Some(path) => match run_capture(&path, &args, Duration::from_secs(120)) {
            Some((stdout, stderr, code)) => {
                let mut text = format!("exit_code={code}\n{stdout}");
                if !stderr.trim().is_empty() {
                    text.push_str(&format!("\n[stderr]\n{stderr}"));
                }
                (text, code == 2 || code == 124)
            }
            None => (format!("启动 {} 失败 failed to launch", t.bin), true),
        },
    }
}

fn cmd_mcp() -> i32 {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let Some(req) = parse_json(&line) else {
            continue;
        };
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
        let id = req.get("id").cloned().unwrap_or(Json::Null);
        if method.starts_with("notifications/") {
            continue;
        }
        let result = match method {
            "initialize" => Json::Obj(vec![
                ("protocolVersion".into(), Json::Str("2024-11-05".into())),
                (
                    "capabilities".into(),
                    Json::Obj(vec![("tools".into(), Json::Obj(vec![]))]),
                ),
                (
                    "serverInfo".into(),
                    Json::Obj(vec![
                        ("name".into(), Json::Str("vetall".into())),
                        ("version".into(), Json::Str(VERSION.into())),
                    ]),
                ),
            ]),
            "tools/list" => Json::Obj(vec![("tools".into(), mcp_tools())]),
            "tools/call" => {
                let params = req.get("params");
                let name = params
                    .and_then(|p| p.get("name"))
                    .and_then(|n| n.as_str())
                    .unwrap_or("");
                let (text, is_error) = mcp_call(name, params.and_then(|p| p.get("arguments")));
                Json::Obj(vec![
                    (
                        "content".into(),
                        Json::Arr(vec![Json::Obj(vec![
                            ("type".into(), Json::Str("text".into())),
                            ("text".into(), Json::Str(text)),
                        ])]),
                    ),
                    ("isError".into(), Json::Bool(is_error)),
                ])
            }
            "ping" => Json::Obj(vec![]),
            _ => {
                let resp = Json::Obj(vec![
                    ("jsonrpc".into(), Json::Str("2.0".into())),
                    ("id".into(), id),
                    (
                        "error".into(),
                        Json::Obj(vec![
                            ("code".into(), Json::Num(-32601.0)),
                            (
                                "message".into(),
                                Json::Str(format!("method not found: {method}")),
                            ),
                        ]),
                    ),
                ]);
                let _ = writeln!(out, "{}", resp.render());
                let _ = out.flush();
                continue;
            }
        };
        let resp = Json::Obj(vec![
            ("jsonrpc".into(), Json::Str("2.0".into())),
            ("id".into(), id),
            ("result".into(), result),
        ]);
        let _ = writeln!(out, "{}", resp.render());
        let _ = out.flush();
    }
    0
}

fn main() {
    // 管道下游提前关闭（如 vetall doctor | head）时按 Unix 惯例静默退出，
    // 而不是 println! 的 broken pipe panic。零依赖：直接调 libc signal。
    #[cfg(unix)]
    unsafe {
        extern "C" {
            fn signal(signum: i32, handler: usize) -> usize;
        }
        signal(13, 0); // SIGPIPE -> SIG_DFL
    }
    let raw: Vec<String> = env::args().skip(1).collect();
    let (lang, args) = detect_lang(&raw);
    let code = match args.first().map(|s| s.as_str()) {
        None | Some("help") | Some("--help") | Some("-h") => {
            print_help(lang);
            0
        }
        Some("version") | Some("--version") | Some("-V") => {
            println!("vetall {VERSION}");
            0
        }
        Some("list") => cmd_list(lang, args.iter().any(|a| a == "--json"), false),
        Some("doctor") => cmd_list(lang, args.iter().any(|a| a == "--json"), true),
        Some("install") => cmd_install(&args[1..], lang),
        Some("mcp") => cmd_mcp(),
        Some("skill") => cmd_skill(&args[1..], lang),
        Some(other) => match find_tool(other) {
            Some(t) => cmd_forward(t, &args[1..], lang),
            None => {
                eprintln!(
                    "vetall: {} {other}",
                    if lang == Lang::Zh {
                        "未知子命令"
                    } else {
                        "unknown subcommand"
                    }
                );
                print_help(lang);
                2
            }
        },
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_cover_family_without_pipefit() {
        let ids: Vec<&str> = TOOLS.iter().map(|t| t.id).collect();
        for want in [
            "send", "unpack", "svg", "moji", "allow", "ingest", "receipt", "probe", "ctx", "course",
        ] {
            assert!(ids.contains(&want), "missing {want}");
        }
        assert!(!ids.contains(&"pipefit"), "pipefit must stay independent");
        assert!(TOOLS.iter().find(|t| t.id == "unpack").unwrap().featured);
    }

    #[test]
    fn lookup_by_id_and_bin() {
        assert_eq!(find_tool("unpack").unwrap().bin, "unpackvet");
        assert_eq!(find_tool("ctxscrub").unwrap().id, "ctx");
        assert!(find_tool("nope").is_none());
    }

    #[test]
    fn json_roundtrip_chinese_and_escapes() {
        let v = parse_json(r#"{"a":"中文\"x\"","b":[1,true,null],"c":{"d":"\u4e2d"}}"#).unwrap();
        assert_eq!(v.get("a").unwrap().as_str().unwrap(), "中文\"x\"");
        let rendered = v.render();
        let v2 = parse_json(&rendered).unwrap();
        assert_eq!(v, v2);
    }

    #[test]
    fn lang_detection() {
        let (l, rest) = detect_lang(&["--lang".into(), "en".into(), "list".into()]);
        assert!(l == Lang::En && rest == vec!["list".to_string()]);
        let (l, _) = detect_lang(&["list".into()]);
        assert!(l == Lang::Zh);
    }

    #[test]
    fn lang_flags_after_tool_subcommand_are_forwarded_untouched() {
        // 子工具自己的 --lang 不能被入口吞掉
        let (l, rest) = detect_lang(&[
            "unpack".into(), "check".into(), "x.zip".into(),
            "--lang".into(), "en".into(),
        ]);
        assert!(l == Lang::Zh);
        assert_eq!(rest, vec!["unpack", "check", "x.zip", "--lang", "en"]);
        // 入口子命令后仍可切语言；--lang=en 形式也认
        let (l, rest) = detect_lang(&["doctor".into(), "--lang=en".into(), "--json".into()]);
        assert!(l == Lang::En && rest == vec!["doctor", "--json"]);
        let (l, rest) = detect_lang(&["--lang=en".into(), "list".into()]);
        assert!(l == Lang::En && rest == vec!["list"]);
    }

    #[test]
    fn mcp_bad_args_shape_is_error_not_silent_drop() {
        let bad = parse_json(r#"{"args":["check",42]}"#).unwrap();
        let (text, is_error) = mcp_call("vet_unpack", Some(&bad));
        assert!(is_error && text.contains("args"));
        let bad2 = parse_json(r#"{"args":"check x.zip"}"#).unwrap();
        let (_, is_error) = mcp_call("vet_unpack", Some(&bad2));
        assert!(is_error);
    }

    #[test]
    fn json_deep_nesting_rejected_not_stack_overflow() {
        let deep = "[".repeat(100_000) + &"]".repeat(100_000);
        assert!(parse_json(&deep).is_none());
        let ok = "[".repeat(64) + "1" + &"]".repeat(64);
        assert!(parse_json(&ok).is_some());
    }

    #[test]
    fn mcp_tools_list_shape() {
        let tools = mcp_tools();
        if let Json::Arr(items) = tools {
            assert_eq!(items.len(), TOOLS.len() + 2);
            assert_eq!(
                items[2].get("name").unwrap().as_str().unwrap(),
                "vet_unpack"
            );
        } else {
            panic!("not array");
        }
    }

    #[test]
    fn mcp_missing_tool_is_error_not_safe() {
        // 用一个不存在的子工具名验证错误路径；真实缺失路径由集成测试覆盖
        let (text, is_error) = mcp_call("vet_nope", None);
        assert!(is_error && text.contains("nope"));
    }
}
