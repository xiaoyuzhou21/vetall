# vetall

**Too many sibling tools? One entry point for all of them.** `vetall` is the
unified entry for the `*vet` preflight family: one binary with subcommands,
one MCP server, one Agent Skill. Zero dependencies, Chinese by default,
English switchable (`vetall --lang en help`).

中文说明（首屏）：[README.md](README.md)

```sh
vetall unpack check suspicious.zip --json   # ★ featured: vet archives before extracting
vetall send check report.docx --json        # hidden-content check before sending Office files
vetall doctor                         # which sub-tools are installed, how to get the rest
vetall mcp                            # one MCP server aggregating every sub-tool
```

## Install

```sh
cargo install vetall
# or one-liner (verifies SHA256):
curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/vetall/main/install.sh | sh
# Windows PowerShell:
irm https://raw.githubusercontent.com/xiaoyuzhou21/vetall/main/install.ps1 | iex
```

Then `vetall install` to fetch the sub-tools via cargo (`--print` for dry run)
and `vetall doctor` to verify. Prebuilt binaries for Linux/macOS/Windows,
a `.deb`, and a macOS `.dmg` are on the
[Releases](https://github.com/xiaoyuzhou21/vetall/releases) page with
`SHA256SUMS.txt`. There is no Windows `setup.exe` yet — the CI environment
has no reliable NSIS/Inno toolchain, and a zip + `install.ps1` beats an
unsigned installer; open an issue if you need one.

Tell your AI: "Install vetall from github.com/xiaoyuzhou21/vetall
(`cargo install vetall` or the repo's install.sh), run `vetall install`,
verify with `vetall doctor`, and wire `vetall mcp` into my MCP client."

## Subcommands

Args and exit codes are forwarded unchanged: `0` ok · `1` findings, stop and
report · `2` the check did not run — **never treat that as safe**.

| Subcommand | Tool | When |
|---|---|---|
| `vetall unpack` ★ | [unpackvet](https://github.com/xiaoyuzhou21/unpackvet) | Before extracting ZIP/TAR: traversal, link escape, zip bombs, RTLO, GBK mojibake |
| `vetall send` | [sendvet](https://github.com/xiaoyuzhou21/sendvet) | Before sending docx/xlsx/pptx: hidden sheets, comments, revisions, notes |
| `vetall svg` | [svgvet](https://github.com/xiaoyuzhou21/svgvet) | AI-generated SVG before it enters your repo: security + quality |
| `vetall moji` | [mojivet](https://github.com/xiaoyuzhou21/mojivet) | Chinese CSV before Excel: mojibake, long numbers, formula injection |
| `vetall allow` | [allowvet](https://github.com/xiaoyuzhou21/allowvet) | Agent allowlist rules vs a dangerous-command corpus |
| `vetall ingest` | [ingestvet](https://github.com/xiaoyuzhou21/ingestvet) | Deterministic pack + receipt before feeding files to an agent |
| `vetall receipt` | [receiptvet](https://github.com/xiaoyuzhou21/receiptvet) | Deterministic receipt ledger + provenance authorization |
| `vetall probe` | [probevet](https://github.com/xiaoyuzhou21/probevet) | Bounded probe execution: timeouts, kill, caps, budget |
| `vetall ctx` | [ctxscrub](https://github.com/xiaoyuzhou21/ctxscrub) | Cross-framework context governance |
| `vetall course` | [coursevet](https://github.com/xiaoyuzhou21/coursevet) | Course-check skill: context hygiene, anti-false-success |

Entry commands: `list [--json]`, `doctor [--json]`, `install [tool...]`,
`mcp`, `skill [install [dir]]`, `version`, `help`.

## MCP & Skill

Point your MCP client at `vetall mcp` (stdio) for `vetall_list`,
`vetall_doctor`, and `vet_<id>` per sub-tool (`{"args": ["check", "x.zip", "--json"]}`).
A missing sub-tool returns `isError=true` with install instructions.

```json
{ "mcpServers": { "vetall": { "command": "vetall", "args": ["mcp"] } } }
```

`vetall skill install` installs the bundled Agent Skill
([skills/vetall/SKILL.md](skills/vetall/SKILL.md)); or
`npx skills add xiaoyuzhou21/vetall`.

## Honest design notes

- vetall is a **dispatcher**, not a reimplementation: it calls the installed
  `*vet` binaries so you always run the real, current checker with identical
  JSON and exit codes. The cost is installing sub-tools first —
  `vetall install` + `vetall doctor` cover that.
- The binary itself has **zero dependencies** (Rust std only). A missing
  sub-tool fails loudly with exit code 2. `coursevet` is skill-type.
- **pipefit stays independent** and is not part of this entry; **unpackvet**
  is featured and remains fully usable standalone.
- Why not "vetkit": a same-direction product already uses that name
  (vetkit.dev, code audit + MCP), so this entry is **vetall** — checked
  free of same-name/same-direction occupants on crates.io, npm, PyPI and
  GitHub on 2026-12-28.

MIT licensed. `cargo test` runs unit + integration tests.
