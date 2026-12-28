# vetall（一检通）一键安装（Windows）：下载 GitHub Releases 预编译包，校验 SHA256
# 用法：irm https://raw.githubusercontent.com/xiaoyuzhou21/vetall/main/install.ps1 | iex
$ErrorActionPreference = "Stop"
$Repo = "xiaoyuzhou21/vetall"
$InstallDir = if ($env:VETALL_INSTALL_DIR) { $env:VETALL_INSTALL_DIR } else { Join-Path $env:USERPROFILE ".local\bin" }
$Version = if ($env:VETALL_VERSION) { $env:VETALL_VERSION } else { "latest" }
$Base = if ($Version -eq "latest") { "https://github.com/$Repo/releases/latest/download" } else { "https://github.com/$Repo/releases/download/$Version" }

$Tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("vetall-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $Tmp | Out-Null
try {
    Write-Host "正在获取 vetall 发布清单…"
    $Sums = (Invoke-WebRequest -Uri "$Base/SHA256SUMS.txt" -UseBasicParsing).Content
    $Asset = [regex]::Match($Sums, "vetall-v[0-9.]*-x86_64-pc-windows-msvc\.zip").Value
    if (-not $Asset) { throw "发布清单里没有 Windows 资产，请到 https://github.com/$Repo/releases 手动下载" }
    Write-Host "下载 $Asset …"
    $Zip = Join-Path $Tmp $Asset
    Invoke-WebRequest -Uri "$Base/$Asset" -OutFile $Zip -UseBasicParsing
    $Expected = ([regex]::Match($Sums, "([0-9a-fA-F]{64})\s+$([regex]::Escape($Asset))")).Groups[1].Value.ToLower()
    $Actual = (Get-FileHash -Path $Zip -Algorithm SHA256).Hash.ToLower()
    if ($Expected -ne $Actual) { throw "SHA256 校验失败！期望 $Expected，实际 $Actual，已中止安装。" }
    Write-Host "SHA256 校验通过。"
    Expand-Archive -Path $Zip -DestinationPath $Tmp -Force
    New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
    Copy-Item (Join-Path $Tmp "vetall.exe") (Join-Path $InstallDir "vetall.exe") -Force
    Write-Host "✓ vetall 已安装到 $InstallDir\vetall.exe"
    if (($env:PATH -split ";") -notcontains $InstallDir) {
        Write-Host "提示：$InstallDir 不在 PATH 里，请把它加入用户环境变量 PATH。"
    }
    Write-Host "下一步：vetall install（补齐子工具）→ vetall doctor（确认就绪）"
    & (Join-Path $InstallDir "vetall.exe") version
} finally {
    Remove-Item -Recurse -Force $Tmp -ErrorAction SilentlyContinue
}
