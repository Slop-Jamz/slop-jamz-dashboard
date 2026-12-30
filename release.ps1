# Builds and tests a release into dist\release. With -Publish it also puts it on
# GitHub, where every user's dashboard will offer it as an update.
#   powershell -ExecutionPolicy Bypass -File release.ps1 -Version 0.3.0 -NotesFile notes.txt [-Publish]
param(
    [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
    [Parameter(Mandatory)][string]$NotesFile,
    [switch]$Publish
)
$ErrorActionPreference = 'Stop'
$NotesFile = (Resolve-Path -LiteralPath $NotesFile).Path
Set-Location -LiteralPath $PSScriptRoot
$repo = 'Slop-Jamz/slop-jamz-dashboard'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:ProgramFiles\GitHub CLI;$env:PATH"
function Assert-Ok($what) { if ($LASTEXITCODE -ne 0) { throw "$what failed" } }

if ($Publish) {
    if (git status --porcelain) { throw 'Commit the changes first, so the release matches the source.' }
    gh auth status; Assert-Ok 'GitHub sign-in check'
}

$toml = [IO.File]::ReadAllText("$PSScriptRoot\Cargo.toml")
$m = [regex]::Match($toml, '(?m)^version = "([\d.]+)"')
if ([version]$Version -lt [version]$m.Groups[1].Value) { throw "Version $Version is older than $($m.Groups[1].Value)." }
$toml = $toml.Remove($m.Index, $m.Length).Insert($m.Index, "version = `"$Version`"")
[IO.File]::WriteAllText("$PSScriptRoot\Cargo.toml", $toml)

# Keep this PC's folder and user names out of the published exe.
$paths = "$PSScriptRoot\target\release-paths.toml"
New-Item -ItemType Directory -Force "$PSScriptRoot\target" | Out-Null
[IO.File]::WriteAllText($paths, @"
[target.x86_64-pc-windows-msvc]
rustflags = [
    "--remap-path-prefix", '$env:USERPROFILE\.cargo=cargo',
    "--remap-path-prefix", '$env:USERPROFILE\.rustup=rustup',
    "--remap-path-prefix", '$PSScriptRoot=app',
]
"@)

cargo --config $paths build --release; Assert-Ok 'Build'
cargo --config $paths test --release; Assert-Ok 'Unit tests'

$out = "$PSScriptRoot\dist\release"
New-Item -ItemType Directory -Force $out | Out-Null
$exe = "$out\Slop-Jamz.exe"
Copy-Item "$PSScriptRoot\target\release\slop-jamz.exe" $exe -Force
$text = [Text.Encoding]::GetEncoding('iso-8859-1').GetString([IO.File]::ReadAllBytes($exe))
foreach ($name in $env:USERNAME, ($env:USERNAME.ToCharArray() -join "`0")) { # plain and UTF-16
    if ($text.IndexOf($name, [StringComparison]::OrdinalIgnoreCase) -ge 0) {
        throw "The exe contains this PC's user name."
    }
}
& "$PSScriptRoot\installer\build.ps1" # only builds when it changed, so the published file stays the same
$info = [ordered]@{
    version = $Version
    sha256  = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash.ToLower()
    size    = (Get-Item -LiteralPath $exe).Length
    notes   = [IO.File]::ReadAllText($NotesFile).Trim()
}
[IO.File]::WriteAllText("$out\update.json", ($info | ConvertTo-Json)) # UTF-8 without a BOM
try { Copy-Item $exe "$PSScriptRoot\dist\Slop Jamz.exe" -Force }
catch { Write-Warning "dist\Slop Jamz.exe is open, so that copy was not replaced." } # only for trying it out
Write-Output "Release $Version is ready in dist\release"

if ($Publish) {
    if (git status --porcelain) {
        git commit -m "Release $Version" -- Cargo.toml Cargo.lock; Assert-Ok 'Commit'
    }
    & "$PSScriptRoot\publish-source.ps1" -Message "Source of version $Version" -Publish
    gh release create "v$Version" $exe "$out\Slop-Jamz-Setup.exe" "$out\update.json" --repo $repo --title "Slop Jamz dashboard $Version" --notes-file $NotesFile --latest; Assert-Ok 'Publishing'
}
