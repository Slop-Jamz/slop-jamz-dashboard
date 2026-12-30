# Builds dist\release\Slop-Jamz-Setup.exe with the C# compiler that is part of Windows. Run by release.ps1.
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

$dashboard = "$work\Slop-Jamz-$version.exe"
if (-not (Test-Path $dashboard)) {
    [Net.ServicePointManager]::SecurityProtocol = 'Tls12'
    (New-Object Net.WebClient).DownloadFile("https://github.com/Slop-Jamz/slop-jamz-dashboard/releases/download/v$version/Slop-Jamz.exe", $dashboard)
}
if ((Get-FileHash -LiteralPath $dashboard -Algorithm SHA256).Hash -ne $sha256) { Remove-Item -LiteralPath $dashboard; throw "Dashboard $version is not the file that was released." }
[IO.File]::WriteAllText("$work\Version.cs", "[assembly: System.Reflection.AssemblyVersion(`"$version.0`")]")

function Build($to, $more) {
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:winexe /platform:anycpu /optimize+ /debug- /warnaserror+ `
        "/out:$to" "/win32icon:$root\assets\icon.ico" "/win32manifest:$PSScriptRoot\app.manifest" "/resource:$root\assets\icon.png,icon.png" `
        /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Core.dll /r:Microsoft.VisualBasic.dll $more `
        "$PSScriptRoot\Installer.cs" "$PSScriptRoot\Uninstaller.cs" "$work\Version.cs"
    if ($LASTEXITCODE -ne 0) { throw 'Building the installer failed' }
    $text = [Text.Encoding]::GetEncoding('iso-8859-1').GetString([IO.File]::ReadAllBytes($to))
    foreach ($name in $env:USERNAME, ($env:USERNAME.ToCharArray() -join "`0")) { # plain and UTF-16
        if ($text.IndexOf($name, [StringComparison]::OrdinalIgnoreCase) -ge 0) { Remove-Item -LiteralPath $to; throw "The installer contains this PC's user name." }
    }
}
Build "$work\Uninstall.exe" @('/define:UNINSTALL')
Build $out @("/resource:$dashboard,dashboard", "/resource:$work\Uninstall.exe,uninstaller")
