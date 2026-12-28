#!/bin/sh
# vetall（一检通）一键安装：下载 GitHub Releases 预编译包，校验 SHA256，装到 ~/.local/bin
# 用法：curl -fsSL https://raw.githubusercontent.com/xiaoyuzhou21/vetall/main/install.sh | sh
# 可选环境变量：VETALL_INSTALL_DIR（安装目录）、VETALL_VERSION（如 v0.1.0，默认 latest）
set -eu

REPO="xiaoyuzhou21/vetall"
INSTALL_DIR="${VETALL_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${VETALL_VERSION:-latest}"

os="$(uname -s)"
arch="$(uname -m)"
case "$os" in
  Linux)  target_os="unknown-linux-gnu" ;;
  Darwin) target_os="apple-darwin" ;;
  *) echo "不支持的操作系统 $os，请到 https://github.com/$REPO/releases 手动下载" >&2; exit 1 ;;
esac
case "$arch" in
  x86_64|amd64) target_arch="x86_64" ;;
  arm64|aarch64) target_arch="aarch64" ;;
  *) echo "不支持的架构 $arch，请到 https://github.com/$REPO/releases 手动下载" >&2; exit 1 ;;
esac
target="${target_arch}-${target_os}"

if [ "$VERSION" = "latest" ]; then
  base="https://github.com/$REPO/releases/latest/download"
else
  base="https://github.com/$REPO/releases/download/$VERSION"
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# 先拿校验清单，确定确切资产名（带版本号）
echo "正在获取 vetall 发布清单（$target）…"
curl -fsSL "$base/SHA256SUMS.txt" -o "$tmp/SHA256SUMS.txt"
asset="$(grep -o "vetall-v[0-9.]*-${target}\.tar\.gz" "$tmp/SHA256SUMS.txt" | head -1 || true)"
if [ -z "$asset" ]; then
  echo "发布清单里没有 $target 的资产，请到 https://github.com/$REPO/releases 手动下载" >&2
  exit 1
fi

echo "下载 $asset …"
curl -fsSL "$base/$asset" -o "$tmp/$asset"

expected="$(grep " $asset\$" "$tmp/SHA256SUMS.txt" | awk '{print $1}')"
if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum "$tmp/$asset" | awk '{print $1}')"
else
  actual="$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')"
fi
if [ "$expected" != "$actual" ]; then
  echo "SHA256 校验失败！期望 $expected，实际 $actual，已中止安装。" >&2
  exit 1
fi
echo "SHA256 校验通过。"

tar -xzf "$tmp/$asset" -C "$tmp"
mkdir -p "$INSTALL_DIR"
install -m 755 "$tmp/vetall" "$INSTALL_DIR/vetall" 2>/dev/null || { cp "$tmp/vetall" "$INSTALL_DIR/vetall"; chmod 755 "$INSTALL_DIR/vetall"; }

echo "✓ vetall 已安装到 $INSTALL_DIR/vetall"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) echo "提示：$INSTALL_DIR 不在 PATH 里，请把它加进 shell 配置。" ;;
esac
echo "下一步：vetall install（补齐子工具）→ vetall doctor（确认就绪）→ vetall unpack check <压缩包> --json"
"$INSTALL_DIR/vetall" version || true
