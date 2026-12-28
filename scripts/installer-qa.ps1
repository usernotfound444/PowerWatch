param([string]$Installer = 'artifacts/PowerWatch_1.0.0_x64-setup.exe')
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$setup = (Resolve-Path -LiteralPath (Join-Path $root $Installer)).Path
$uninstallKeys = @(
  'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*',
  'HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
function Get-PowerWatchInstall {
  Get-ItemProperty $uninstallKeys -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -eq 'PowerWatch' }
}
if ((Get-PowerWatchInstall) -or (Get-Process powerwatch -ErrorAction SilentlyContinue)) {
  throw 'An existing PowerWatch installation or running instance was found. Installer QA was skipped.'
}
$qa = Join-Path $root ('.tools\installer-qa-' + [guid]::NewGuid().ToString())
$destination = Join-Path $qa 'app'
New-Item -ItemType Directory -Path $qa -Force | Out-Null
$result = Start-Process -FilePath $setup -ArgumentList @('/S', "/D=$destination") -Wait -PassThru
if ($result.ExitCode -ne 0) { throw "Installer exited with code $($result.ExitCode)." }
$installed = @(Get-PowerWatchInstall)
if ($installed.Count -ne 1 -or ([string]$installed[0].InstallLocation).Trim('"').TrimEnd('\') -ne $destination.TrimEnd('\')) {
  throw "Installed location could not be verified. Inspect $destination before uninstalling."
}
$exe = Join-Path $destination 'powerwatch.exe'
$uninstall = @(Get-ChildItem -LiteralPath $destination -Filter '*uninstall*.exe' -File)
if (!(Test-Path -LiteralPath $exe) -or $uninstall.Count -ne 1) { throw 'Installed executable or uninstaller was not found.' }
$data = Join-Path $qa 'data'
New-Item -ItemType Directory -Path $data | Out-Null
$process = $null
try {
  $process = Start-Process -FilePath $exe -ArgumentList @('--data-dir', ('"' + $data + '"')) -PassThru
  $deadline = (Get-Date).AddSeconds(45)
  do {
    Start-Sleep -Milliseconds 500
    $process.Refresh()
    if ($process.HasExited) { throw 'Installed application exited before showing its window.' }
  } while ($process.MainWindowHandle -eq 0 -and (Get-Date) -lt $deadline)
  if ($process.MainWindowHandle -eq 0) { throw 'Installed application did not show a window.' }
  Start-Sleep -Seconds 10
  if (!(Test-Path -LiteralPath (Join-Path $data 'powerwatch.db'))) { throw 'Installed application did not create its database.' }
} finally {
  if ($process) { $process.Refresh() }
  if ($process -and !$process.HasExited) {
    [void]$process.CloseMainWindow()
    if (!$process.WaitForExit(10000)) { Stop-Process -Id $process.Id -Force }
  }
  # Only remove the installation whose location was verified above.
  $removed = Start-Process -FilePath $uninstall[0].FullName -ArgumentList '/S' -Wait -PassThru
  if ($removed.ExitCode -ne 0 -or (Get-PowerWatchInstall) -or (Test-Path -LiteralPath $exe)) {
    throw 'Uninstallation could not be verified.'
  }
}
Write-Output 'Installer, installed application launch, local database creation and uninstall passed.'
