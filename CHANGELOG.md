# 更新日志 Changelog

## 0.1.0（2026-12-28）

- 首版：*vet 体检工具族统一入口 **vetall（一检通）**。
  原计划名 vetkit 因已有同方向产品（vetkit.dev）改名，四查通过。
- 单二进制多子命令分发：unpack（★主推 unpackvet）/ send / svg / moji /
  allow / ingest / receipt / probe / ctx / course，参数与退出码原样透传。
- 入口子命令：list / doctor / install / mcp / skill / version / help，
  中文默认，`--lang en` 切英文，`--json` 机读输出。
- 单 MCP 服务器（stdio，零依赖）：vetall_list、vetall_doctor、vet_<id>。
- 单 Skill 包：skills/vetall/SKILL.md，`vetall skill install` 一键装。
- 诚实标注依赖：分发器调用已安装的 *vet 二进制，未装退出码 2 明确报错。
- pipefit 独立不并入；unpackvet 主推且保留独立使用。
- 一键安装三件套：install.sh / install.ps1（SHA256 校验）+ AI 一句话 + llms.txt。
