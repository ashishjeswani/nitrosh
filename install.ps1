# nitrosh installer for Windows (PowerShell 5.1+).
#
#   irm https://raw.githubusercontent.com/ashishjeswani/nitrosh/main/install.ps1 | iex
#
# Downloads the prebuilt binary for this CPU from GitHub Releases, verifies its SHA-256,
# installs it to %LOCALAPPDATA%\nitrosh\nitrosh.exe and registers the nitrosh MCP server with
# every AI agent it detects. Existing configs are backed up as *.nitrosh.bak. Nothing is blocked.
# Environment: NITROSH_VERSION=v0.1.0 (default latest), NITROSH_NO_RULES=1, NITROSH_ONLY=claude-code
$ErrorActionPreference = 'Stop'
$repo = 'ashishjeswani/nitrosh'
$arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64' -or $env:PROCESSOR_ARCHITEW6432 -eq 'ARM64') { 'arm64' } else { 'x86_64' }
$asset = "nitrosh-windows-$arch.exe"
$version = if ($env:NITROSH_VERSION) { $env:NITROSH_VERSION } else { 'latest' }
$base = if ($version -eq 'latest') { "https://github.com/$repo/releases/latest/download" } else { "https://github.com/$repo/releases/download/$version" }
if ($env:NITROSH_DOWNLOAD_BASE) { $base = $env:NITROSH_DOWNLOAD_BASE }   # mirror / testing override

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("nitrosh-" + [guid]::NewGuid())
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Write-Host "nitrosh: downloading $asset ($version)"
    $exe = Join-Path $tmp $asset
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset" -OutFile $exe
    $sumsPath = Join-Path $tmp 'SHA256SUMS.txt'
    Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS.txt" -OutFile $sumsPath
    $sums = [IO.File]::ReadAllText($sumsPath)
    $line = ($sums -split "`n") | Where-Object { $_ -match "\s\*?$([regex]::Escape($asset))\s*$" } | Select-Object -First 1
    if (-not $line) { throw "no checksum for $asset" }
    $expected = ($line -split '\s+')[0].ToLowerInvariant()
    $actual = (Get-FileHash $exe -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($expected -ne $actual) { throw "checksum mismatch for $asset (expected $expected, got $actual)" }
    Write-Host "nitrosh: checksum verified"

    $installArgs = @('install')
    if (-not $env:NITROSH_NO_RULES) { $installArgs += '--with-rules' }
    if ($env:NITROSH_ONLY) { $installArgs += @('--only', $env:NITROSH_ONLY) }
    # Copies itself to %LOCALAPPDATA%\nitrosh\nitrosh.exe and configures detected agents.
    & $exe @installArgs
    if ($LASTEXITCODE -ne 0) { throw "nitrosh install failed ($LASTEXITCODE)" }
    Write-Host "nitrosh: done. Restart your AI agent to load nitrosh."
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
