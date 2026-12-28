# vetall（一检通）

**同线项目太多，一个入口全搞定。** `vetall` 是 `*vet` 体检工具族的统一入口：
单二进制多子命令 + 单 MCP 服务器 + 单 Skill 包，零依赖，中文默认（可切英文）。

发送文件、解压压缩包、把数据喂给 agent、信任权限配置之前，先跑一遍体检——
以前要记十个工具名，现在记一个 `vetall`。

```sh
vetall unpack check suspicious.zip --json   # ★主推：解压前体检
vetall send check report.docx --json        # 发送 Office 文件前查隐藏内容
vetall doctor                         # 本机哪些子工具已装、缺的怎么补
vetall mcp                            # 一个 MCP 服务器聚合全部子工具
```

English: [README.en.md](README.en.md)

## 一键安装（三件套）

**一键脚本**（自动校验 SHA256，装到 `~/.local/bin`）：

```sh
# macOS / Linux
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/vetall/main/install.sh | sh
```

```powershell
# Windows PowerShell
irm https://raw.githubusercontent.com/xiaoyuzhou21/vetall/main/install.ps1 | iex
```

> 不放心 `curl | sh` 很正常：脚本很短，先打开 [install.sh](install.sh) 看完再跑，
> 或按下面手动下载表来。

**一句话让 AI 安装**：把这句发给你的 AI——

> 从 github.com/xiaoyuzhou21/vetall 安装 vetall 统一入口（`cargo install vetall`
> 或运行仓库里的 install.sh），然后运行 `vetall install` 补齐子工具、
> `vetall doctor` 确认全部就绪，再把 `vetall mcp` 配进我的 MCP 客户端。

**手动下载**（到 [Releases](https://github.com/xiaoyuzhou21/vetall/releases)
找最新版，对照 `SHA256SUMS.txt` 校验）：

| 下载这个 | 适合谁 | 怎么装 |
|---|---|---|
| `vetall-v*-x86_64-unknown-linux-gnu.tar.gz` | Linux x64 | 解压，把 `vetall` 放进 PATH |
| `vetall-v*-aarch64-unknown-linux-gnu.tar.gz` | Linux ARM64 | 同上 |
| `vetall-v*-x86_64-apple-darwin.tar.gz` / `vetall-v*-aarch64-apple-darwin.tar.gz` | macOS Intel / Apple 芯片 | 解压，把 `vetall` 放进 PATH |
| `vetall-v*-apple-darwin.dmg` | macOS 想拖拽安装 | 打开 dmg，把 `vetall` 拖到任意 PATH 目录 |
| `vetall-v*-x86_64-pc-windows-msvc.zip` | Windows x64 | 解压，把 `vetall.exe` 放进 PATH |
| `vetall_*_amd64.deb` | Debian/Ubuntu | `sudo dpkg -i vetall_*_amd64.deb` |
| `install.sh` / `install.ps1` | 不想手动挑包 | 直接运行，自动下载+校验+安装 |

> Windows 暂无 `setup.exe` 安装器：CI 环境没有可靠的 NSIS/Inno 工具链，
> 硬凑一个未签名安装器不如 zip + `install.ps1` 诚实；有需求请开 issue。
> 也可以 `cargo install vetall`（crates.io）。

装完入口后补齐子工具：`vetall install`（用 cargo 逐个装，`--print` 只打印命令），
再 `vetall doctor` 确认。

## 子命令清单

参数原样转发给对应工具，退出码原样透传：`0`=通过 · `1`=有发现，停下报告 ·
`2`=检查根本没跑成，**绝不能当成安全**。

| 子命令 | 工具 | 什么时候跑 |
|---|---|---|
| `vetall unpack` ★主推 | [unpackvet](https://github.com/xiaoyuzhou21/unpackvet) | 解压 ZIP/TAR 前：路径穿越、链接逃逸、解压炸弹、RTLO 伪装、GBK 乱码 |
| `vetall send` | [sendvet](https://github.com/xiaoyuzhou21/sendvet) | 发送 docx/xlsx/pptx 前：隐藏表、批注、修订、演讲者备注、外部连接 |
| `vetall svg` | [svgvet](https://github.com/xiaoyuzhou21/svgvet) | AI 生成的 SVG 入库前：安全 + 质量双轴，只报不改 |
| `vetall moji` | [mojivet](https://github.com/xiaoyuzhou21/mojivet) | 中文 CSV 进 Excel 前：GBK 乱码、长数字防损坏、公式注入 |
| `vetall allow` | [allowvet](https://github.com/xiaoyuzhou21/allowvet) | 信任 agent 权限放行规则前：危险命令语料模拟三家规则 |
| `vetall ingest` | [ingestvet](https://github.com/xiaoyuzhou21/ingestvet) | 文件喂给 agent 前：确定性打包 JSONL + 回执 |
| `vetall receipt` | [receiptvet](https://github.com/xiaoyuzhou21/receiptvet) | 确定性回执账本 + 来源授权 |
| `vetall probe` | [probevet](https://github.com/xiaoyuzhou21/probevet) | 有界探针执行：超时/进程组击杀/输出上限/总预算 |
| `vetall ctx` | [ctxscrub](https://github.com/xiaoyuzhou21/ctxscrub) | 跨框架上下文治理：来源 schema、写入闸门、可撤销账本 |
| `vetall course` | [coursevet](https://github.com/xiaoyuzhou21/coursevet) | 航向体检 Skill：上下文污染/钻牛角尖/假成功 |

入口子命令：`list [--json]`（清单与安装状态）、`doctor [--json]`（本机体检）、
`install [子工具...]`（补齐子工具）、`mcp`（MCP 服务器）、
`skill [install [目录]]`（打印/安装 Skill）、`version`、`help`。
英文界面：`vetall --lang en help` 或 `VETALL_LANG=en`。

## MCP：一个服务器聚合全部

把 MCP 客户端指向 `vetall mcp`（stdio），得到 `vetall_list`、`vetall_doctor`
和每个子工具的 `vet_<id>`（如 `vet_unpack`），参数 `{"args": ["check", "x.zip", "--json"]}`
原样转发，返回含 `exit_code=` 的文本；子工具未安装时 `isError=true` 并给出安装命令。

```json
{ "mcpServers": { "vetall": { "command": "vetall", "args": ["mcp"] } } }
```

## Skill：一个技能教 agent 全部

```sh
vetall skill install            # 装到 ~/.agents/skills/vetall
npx skills add xiaoyuzhou21/vetall   # 或用技能选择器
```

技能本体在 [skills/vetall/SKILL.md](skills/vetall/SKILL.md)，
教 agent 什么时候跑哪个子命令、JSON 怎么读、退出码怎么分支。

## 形态与诚实标注

- **为什么是分发器而不是内嵌全部逻辑**：各子工具独立迭代、独立发版，
  内嵌会让统一入口永远落后一版且体积膨胀；分发器保证你跑的永远是子工具本体，
  退出码/JSON 与独立使用完全一致。代价是需要先装子工具——`vetall install`
  一键补齐，`vetall doctor` 随时自查。
- **依赖**：vetall 本体零依赖（纯 Rust 标准库）；子工具未装时以退出码 2
  明确报错 + 安装命令，绝不假装检查过。`coursevet` 是 Skill 型工具，
  无独立二进制时走技能安装。
- **pipefit 独立**，不并入本入口；**unpackvet 主推**，同时保留独立仓与独立使用。
- 为什么不叫 vetkit：四查发现已有同方向产品 vetkit（vetkit.dev，代码审计 +
  MCP），为避免混淆改名 **vetall（一检通）**；crates.io / npm / PyPI / GitHub
  四查均无同名同方向占用（2026-12-28 核查）。

## 开发

```sh
cargo test        # 单元 + 集成测试（转发/退出码/MCP/未安装路径）
cargo build --release
```

许可证：MIT。
