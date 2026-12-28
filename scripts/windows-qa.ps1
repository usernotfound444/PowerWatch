param(
  [string]$Executable = 'src-tauri/target/x86_64-pc-windows-msvc/release/powerwatch.exe',
  [ValidateRange(10,120)][int]$Seconds = 20,
  [string]$ScreenshotPath,
  [switch]$VerifyUi
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = (Resolve-Path -LiteralPath (Join-Path $root $Executable)).Path
if (Get-Process -Name powerwatch -ErrorAction SilentlyContinue) { throw 'PowerWatch is already running. Close it before running isolated QA.' }
$qa = Join-Path $root ('.tools\qa\' + [guid]::NewGuid().ToString())
New-Item -ItemType Directory -Path $qa -Force | Out-Null

function Get-PowerWatchTree([int]$RootId) {
  $links = @(Get-CimInstance -Query 'SELECT ProcessId, ParentProcessId FROM Win32_Process')
  $ids = [System.Collections.Generic.HashSet[int]]::new()
  [void]$ids.Add($RootId)
  do {
    $changed = $false
    foreach ($link in $links) {
      if ($ids.Contains([int]$link.ParentProcessId) -and $ids.Add([int]$link.ProcessId)) { $changed = $true }
    }
  } while ($changed)
  foreach ($id in $ids) {
    $p = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($p) {
      try { @{ Key = "$id-$($p.StartTime.Ticks)"; Cpu = $p.TotalProcessorTime.TotalSeconds; Memory = $p.WorkingSet64; Root = $id -eq $RootId } } catch {}
    }
  }
}
function Get-DatabaseBytes([string]$Directory) {
  $sum = 0L
  foreach ($name in @('powerwatch.db', 'powerwatch.db-wal', 'powerwatch.db-shm')) {
    $path = Join-Path $Directory $name
    try {
      $file = [System.IO.File]::Open($path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read,
        ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
      try { $sum += $file.Length } finally { $file.Dispose() }
    } catch [System.IO.FileNotFoundException] {} catch [System.IO.DirectoryNotFoundException] {}
  }
  return $sum
}
function Save-PowerWatchWindow([System.Diagnostics.Process]$Process, [string]$Path) {
  Add-Type -AssemblyName System.Drawing
  if (!('PowerWatchCapture' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class PowerWatchCapture {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
}
'@
  }
  $Process.Refresh()
  $handle = $Process.MainWindowHandle
  [void][PowerWatchCapture]::ShowWindow($handle, 9)
  [void][PowerWatchCapture]::SetForegroundWindow($handle)
  Start-Sleep -Milliseconds 700
  if ([PowerWatchCapture]::GetForegroundWindow() -ne $handle) { throw 'PowerWatch could not be brought to the foreground. Screenshot skipped.' }
  $rect = New-Object PowerWatchCapture+RECT
  if (![PowerWatchCapture]::GetClientRect($handle, [ref]$rect)) { throw 'Unable to locate PowerWatch window.' }
  $origin = New-Object PowerWatchCapture+POINT
  if (![PowerWatchCapture]::ClientToScreen($handle, [ref]$origin)) { throw 'Unable to locate PowerWatch client area.' }
  $width = $rect.Right - $rect.Left
  $height = $rect.Bottom - $rect.Top
  if ($width -lt 300 -or $height -lt 200) { throw 'Invalid PowerWatch window bounds.' }
  $bitmap = [System.Drawing.Bitmap]::new($width, $height)
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  try {
    $graphics.CopyFromScreen($origin.X, $origin.Y, 0, 0, $bitmap.Size)
    $parent = Split-Path -Parent $Path
    if ($parent) { New-Item -ItemType Directory -Path $parent -Force | Out-Null }
    $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
  } finally { $graphics.Dispose(); $bitmap.Dispose() }
}
function Test-PowerWatchNavigation([System.Diagnostics.Process]$Process) {
  Add-Type -AssemblyName UIAutomationClient
  Add-Type -AssemblyName UIAutomationTypes
  $Process.Refresh()
  $rootElement = [System.Windows.Automation.AutomationElement]::FromHandle($Process.MainWindowHandle)
  $buttonType = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
    [System.Windows.Automation.ControlType]::Button)
  $checks = @()
  foreach ($name in @('Battery','Power','CPU','GPU','Memory','Storage','Thermals','Diagnostics','Drain analysis','History','Alerts','Profiles','Reports','Settings','Overview')) {
    $nameCondition = [System.Windows.Automation.PropertyCondition]::new(
      [System.Windows.Automation.AutomationElement]::NameProperty, $name)
    $condition = [System.Windows.Automation.AndCondition]::new($buttonType, $nameCondition)
    $button = $rootElement.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
    $pattern = $null
    $ok = $false
    $notification = $false
    if ($button -and $button.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
      try { $pattern.Invoke(); $ok = $true; Start-Sleep -Milliseconds 250 } catch {}
    }
    if ($name -eq 'Alerts' -and $ok) {
      $testName = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, 'Test notification')
      $test = $rootElement.FindFirst([System.Windows.Automation.TreeScope]::Descendants,
        [System.Windows.Automation.AndCondition]::new($buttonType, $testName))
      $testPattern = $null
      if ($test -and $test.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$testPattern)) {
        try { $testPattern.Invoke(); $notification = $true } catch {}
      }
    }
    $checks += @{ Page = $name; Invoked = $ok; NotificationRequested = $notification }
  }
  return $checks
}

function Measure-PowerWatch([bool]$Paused, [string]$Directory, [string]$ImagePath) {
  New-Item -ItemType Directory -Path $Directory -Force | Out-Null
  $arguments = @('--data-dir', ('"' + $Directory + '"'))
  if ($Paused) { $arguments += '--start-paused' }
  $watch = [System.Diagnostics.Stopwatch]::StartNew()
  $process = Start-Process -FilePath $exe -ArgumentList $arguments -WindowStyle Normal -PassThru
  try {
    $deadline = (Get-Date).AddSeconds(45)
    do {
      Start-Sleep -Milliseconds 500
      $process.Refresh()
      if ($process.HasExited) { throw 'PowerWatch exited before its window appeared.' }
    } while ($process.MainWindowHandle -eq 0 -and (Get-Date) -lt $deadline)
    if ($process.MainWindowHandle -eq 0) { throw 'PowerWatch window did not appear.' }
    $startup = $watch.Elapsed.TotalSeconds
    Start-Sleep -Seconds 8
    $navigation = @()
    if ($VerifyUi -and !$Paused) { $navigation = @(Test-PowerWatchNavigation $process); Start-Sleep -Seconds 5 }
    if ($ImagePath) { Save-PowerWatchWindow $process $ImagePath }
    $before = @(Get-PowerWatchTree $process.Id)
    $dbBefore = Get-DatabaseBytes $Directory
    $timer = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $Seconds
    $after = @(Get-PowerWatchTree $process.Id)
    $timer.Stop()
    $initial = @{}
    foreach ($p in $before) { $initial[$p.Key] = $p.Cpu }
    $cpu = 0.0
    $matched = 0
    foreach ($p in $after) {
      if ($initial.ContainsKey($p.Key)) {
        $matched++
        $cpu += [math]::Max(0.0, [double]$p.Cpu - [double]$initial[$p.Key])
      }
    }
    if ($matched -eq 0) { throw 'No matching processes were found across the measurement interval.' }
    $dbAfter = Get-DatabaseBytes $Directory
    $rootMemory = ($after | Where-Object { $_.Root } | ForEach-Object { $_.Memory } | Measure-Object -Sum).Sum
    $treeMemory = ($after | ForEach-Object { $_.Memory } | Measure-Object -Sum).Sum
    return @{
      Mode = $(if ($Paused) { 'paused' } else { 'active' })
      StartupSeconds = [math]::Round($startup, 2)
      SampleSeconds = [math]::Round($timer.Elapsed.TotalSeconds, 2)
      CpuPercentOfMachine = [math]::Round(100 * $cpu / $timer.Elapsed.TotalSeconds / [Environment]::ProcessorCount, 3)
      CpuSeconds = [math]::Round($cpu, 3)
      MatchedProcesses = $matched
      LogicalProcessors = [Environment]::ProcessorCount
      NativeWorkingSetMiB = [math]::Round($rootMemory / 1MB, 1)
      ProcessTreeWorkingSetMiB = [math]::Round($treeMemory / 1MB, 1)
      DatabaseBeforeBytes = $dbBefore
      DatabaseAfterBytes = $dbAfter
      DatabaseGrowthBytes = $dbAfter - $dbBefore
      Navigation = $navigation
    }
  } finally {
    $process.Refresh()
    if (!$process.HasExited) {
      [void]$process.CloseMainWindow()
      if (!$process.WaitForExit(10000)) { Stop-Process -Id $process.Id -Force }
    }
  }
}
$results = @(
  Measure-PowerWatch $false (Join-Path $qa 'active') $ScreenshotPath
  Measure-PowerWatch $true (Join-Path $qa 'paused') ''
)
$results | ConvertTo-Json -Depth 3 | Set-Content -LiteralPath (Join-Path $qa 'benchmark.json') -Encoding utf8
$results | ConvertTo-Json -Depth 3
Write-Output "Local QA output: $qa"
