# Builds dist\release\Slop-Jamz-Setup.exe with the C# compiler that is part of Windows. Run by release.ps1.
#   powershell -ExecutionPolicy Bypass -File installer\build.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
New-Item -ItemType Directory -Force "$root\dist\release" | Out-Null
$out = "$root\dist\release\Slop-Jamz-Setup.exe"
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:winexe /platform:anycpu /optimize+ /debug- /warnaserror+ `
    "/out:$out" "/win32icon:$root\assets\icon.ico" "/win32manifest:$PSScriptRoot\app.manifest" "/resource:$root\assets\icon.png,icon.png" `
    /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Web.Extensions.dll /r:System.Core.dll /r:Microsoft.VisualBasic.dll "$PSScriptRoot\Installer.cs" "$PSScriptRoot\Uninstaller.cs"
if ($LASTEXITCODE -ne 0) { throw 'Building the installer failed' }
$text = [Text.Encoding]::GetEncoding('iso-8859-1').GetString([IO.File]::ReadAllBytes($out))
foreach ($name in $env:USERNAME, ($env:USERNAME.ToCharArray() -join "`0")) { # plain and UTF-16
    if ($text.IndexOf($name, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "The installer contains this PC's user name." }
}
