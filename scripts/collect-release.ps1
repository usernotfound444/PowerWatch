param([string]$OutputDirectory = 'artifacts')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$bundle = Join-Path $root 'src-tauri\target\x86_64-pc-windows-msvc\release\bundle\nsis'
$installer = Get-ChildItem -LiteralPath $bundle -Filter '*-setup.exe' -File | Select-Object -First 1
if (!$installer) { throw "No NSIS installer found in $bundle" }
$out = Join-Path $root $OutputDirectory
New-Item -ItemType Directory -Path $out -Force | Out-Null
$name = 'PowerWatch_1.0.0_x64-setup.exe'
$destination = Join-Path $out $name
Copy-Item -LiteralPath $installer.FullName -Destination $destination -Force
$hash = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Value "$hash  $name" -Encoding ascii
Get-Item -LiteralPath $destination | Select-Object Name,Length
Write-Output $hash
