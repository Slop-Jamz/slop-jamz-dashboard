# Builds dist\release\Slop-Jamz-Setup.exe with Inno Setup 7 (free for non-commercial use, jrsoftware.org). Run by release.ps1.
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1
# Skipped when nothing changed: antivirus programs judge a file by its hash, so a new one starts from zero.
$ErrorActionPreference = 'Stop'
# The dashboard inside. Fixed, so the size stays the same; it updates itself after installing.
$version = '0.6.2'
$sha256 = '2ce97479b4ff30a61ed132eb4ee4c801c4435d7140da976dc77cf952b3151d86'

$root = Split-Path $PSScriptRoot
$work = "$root\target\installer"
$out = "$root\dist\release\Slop-Jamz-Setup.exe"
New-Item -ItemType Directory -Force "$root\dist\release", $work | Out-Null
$sources = @(Get-ChildItem -LiteralPath $PSScriptRoot -File) + (Get-Item "$root\assets\icon.ico", "$root\assets\icon.png")
if ((Test-Path $out) -and -not ($sources | Where-Object LastWriteTime -gt (Get-Item $out).LastWriteTime)) { 'The installer has not changed.'; return }

$iscc = 'C:\Tools', $env:ProgramFiles, ${env:ProgramFiles(x86)}, "$env:LOCALAPPDATA\Programs" | ForEach-Object { "$_\Inno Setup 7\ISCC.exe" } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw 'Install Inno Setup 7 from https://jrsoftware.org/isdl.php first.' }

$dashboard = "$work\Slop-Jamz-$version.exe"
if (-not (Test-Path $dashboard)) {
    [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
    (New-Object Net.WebClient).DownloadFile("https://github.com/Slop-Jamz/slop-jamz-dashboard/releases/download/v$version/Slop-Jamz.exe", $dashboard)
}
if ((Get-FileHash -LiteralPath $dashboard -Algorithm SHA256).Hash -ne $sha256) { Remove-Item -LiteralPath $dashboard; throw "Dashboard $version is not the file that was released." }

& $iscc /Qp "/DVersion=$version" "/DDashboard=$dashboard" "$PSScriptRoot\setup.iss"
if ($LASTEXITCODE -ne 0) { throw 'Building the installer failed' }
$text = [Text.Encoding]::GetEncoding('iso-8859-1').GetString([IO.File]::ReadAllBytes($out))
foreach ($name in $env:USERNAME, ($env:USERNAME.ToCharArray() -join "`0")) { # plain and UTF-16
    if ($text.IndexOf($name, [StringComparison]::OrdinalIgnoreCase) -ge 0) { Remove-Item -LiteralPath $out; throw "The installer contains this PC's user name." }
}
