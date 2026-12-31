# 更新日志 Changelog

## 0.1.2（2026-12-31）

- 修 doctor/install 假就绪：子工具同名文件存在但不可执行时（下载残留、
  权限丢失），此前 `vetall doctor` 报 ✓ 已安装、`vetall install` 跳过补装，
  真转发时才 Permission denied。现在按当前用户实际执行权限判断，
  不可执行即视为未安装并给出安装提示。
- 修 MCP 服务器可被深层嵌套 JSON 打崩：解析器加 128 层限深，
  超深请求被拒绝且服务器继续处理后续请求，不再栈溢出 abort。

## 0.1.1（2026-12-28）

- 修转发吞参数：语言开关只在子命令之前（或入口子命令之后）消费，
  转发给子工具的参数原样保留，子工具自己的 `--lang en` 不再被入口吃掉；
  新增 `--lang=en` 形式。
- 修 MCP 大输出崩溃：子工具输出超过 64KB 且含中文时，截断按字符边界
  回退（此前按字节切会 panic）；捕获读取改为有界排空，大输出不再
  吃满内存或堵死管道到超时。
- MCP 参数校验：`args` 不是字符串数组时明确报错，不再静默丢弃
  非字符串参数后假装原样转发。
- 管道下游提前关闭（`vetall doctor | head`）时静默退出，不再 broken pipe panic。
- CI 加并发取消与超时，避免 macOS runner 排队堆积导致整轮被取消标红。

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
