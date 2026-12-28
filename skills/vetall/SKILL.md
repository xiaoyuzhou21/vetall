---
name: vetall
description: 一检通 vetall 统一入口——发送/解压/喂数据/信任配置之前，先用一个命令跑 *vet 体检族（unpackvet 主推、sendvet、svgvet、mojivet、allowvet、ingestvet、receiptvet、probevet、ctxscrub、coursevet）。Use before sending Office files, extracting archives, feeding data to an agent, or trusting agent permission rules; one entry point (CLI + MCP + skill) for the whole *vet preflight family.
---

# vetall（一检通）— 体检工具族统一入口

一个命令跑全部体检。`vetall` 是分发器：它调用已安装的 `*vet` 二进制，
参数与退出码原样透传（`0`=通过，`1`=有发现，停下报告，`2`=检查根本没跑成，
**绝不能当成安全**）。没装的子工具会明确报错并给出安装命令。

## 什么时候跑哪个

| 场景 | 命令 |
|---|---|
| 解压别人给的 ZIP/TAR 前（★主推） | `vetall unpack check <file.zip> --json` |
| 发送/分享 docx/xlsx/pptx 前 | `vetall send check <file> --json` |
| AI 生成或来历不明的 SVG 入库/内联前 | `vetall svg check <file.svg> --json` |
| 中文 CSV 进 Excel/WPS 或发给别人前 | `vetall moji check <file.csv> --json` |
| 信任编码 agent 的权限放行规则前 | `vetall allow --help`（先看用法） |
| 把表格/数据库/导出文件喂给 agent 前 | `vetall ingest check <file> --json` |
| 需要确定性回执/来源授权时 | `vetall receipt <args...>` |
| 有界地并行跑外部探针命令时 | `vetall probe <args...>` |
| 跨框架上下文治理（来源/写入闸门/撤销） | `vetall ctx <args...>` |
| 航向体检：上下文污染/钻牛角尖/假成功 | `vetall course`（Skill 型工具） |

子命令参数与各工具本体完全一致，不确定时先跑 `vetall <子命令> --help`。

## 入口命令

```sh
vetall list [--json]        # 全部子工具与安装状态
vetall doctor [--json]      # 本机体检：已装版本 + 缺失安装提示
vetall install [子工具...]   # cargo 安装子工具（--print 只打印）
vetall mcp                  # MCP 服务器（stdio），一个服务器聚合全部子工具
vetall skill install [目录]  # 安装本 Skill
```

## MCP 用法

把 MCP 客户端指向 `vetall mcp` 即可，一个服务器提供 `vetall_list`、
`vetall_doctor` 与每个子工具的 `vet_<id>`（如 `vet_unpack`），
参数 `{"args": ["check", "file.zip", "--json"]}` 原样转发。

## 约定

- 优先 `--json`，按退出码分支：`0` 可继续 · `1` 有发现，停下报告 ·
  `2` 没跑成，绝不当安全。
- 报告时不回显工具刻意扣下的敏感值；干净的报告也不等于保证安全。
- 中文默认；英文界面 `vetall --lang en <命令>` 或 `VETALL_LANG=en`。
- `pipefit` 独立发展，不在本入口内；`unpackvet` 主推且可独立使用。

## 安装

```sh
cargo install vetall
# 或一键脚本（自动校验 SHA256）：
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/vetall/main/install.sh | sh
vetall install   # 再补齐子工具
```

让你的 AI 安装时可以这样说：「从 github.com/xiaoyuzhou21/vetall 安装 vetall
统一入口（cargo install vetall 或跑仓库里的 install.sh），然后运行
vetall install 补齐子工具、vetall doctor 确认全部就绪。」
