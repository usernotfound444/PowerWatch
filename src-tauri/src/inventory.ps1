$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
$computer = Get-CimInstance Win32_ComputerSystem
$os = Get-CimInstance Win32_OperatingSystem
$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object {
  $vendor = if ($_.Name -match 'NVIDIA') { 'NVIDIA' } elseif ($_.Name -match 'Intel') { 'Intel' } elseif ($_.Name -match 'AMD|Radeon') { 'AMD' } else { 'Other' }
  @{ name = [string]$_.Name; vendor = $vendor; driver = [string]$_.DriverVersion }
})
$physical = @(Get-PhysicalDisk | ForEach-Object {
  $disk = $_
  $reliability = $null
  try { $reliability = $disk | Get-StorageReliabilityCounter -ErrorAction Stop } catch {}
  $temp = if ($null -ne $reliability.Temperature -and $reliability.Temperature -gt 0 -and $reliability.Temperature -lt 150) { [double]$reliability.Temperature } else { $null }
  @{ name = [string]$disk.FriendlyName; mount = ''; total = [uint64]$disk.Size; kind = [string]$disk.MediaType; fileSystem = ''; temperatureC = $temp; health = [string]$disk.HealthStatus; interface = [string]$disk.BusType }
})
$form = switch ([int]$computer.PCSystemType) { 1 {'Desktop'} 2 {'Mobile'} 3 {'Workstation'} 4 {'Server'} 5 {'Server'} default {'Unknown'} }
$brightness = @(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | ForEach-Object { [double]$_.CurrentBrightness })
$sleep = @(Get-WinEvent -FilterHashtable @{ LogName='System'; ProviderName='Microsoft-Windows-Power-Troubleshooter'; Id=1 } -MaxEvents 30 -ErrorAction SilentlyContinue | ForEach-Object {
  try {
    $xml = [xml]$_.ToXml()
    $data = @{}
    foreach ($item in $xml.Event.EventData.Data) { $data[[string]$item.Name] = [string]$item.'#text' }
    if ($data.SleepTime -and $data.WakeTime) {
      $style = [Globalization.DateTimeStyles]::AssumeUniversal
      $culture = [Globalization.CultureInfo]::InvariantCulture
      $start = [DateTimeOffset]::Parse($data.SleepTime, $culture, $style).ToUnixTimeMilliseconds()
      $end = [DateTimeOffset]::Parse($data.WakeTime, $culture, $style).ToUnixTimeMilliseconds()
      $reason = switch ($data.WakeSourceType) { '1' {'Power button'} '3' {'Hibernate transition'} '5' {'Device'} '6' {'Timer'} default {'Unknown'} }
      if ($end -gt $start) { @{ start = $start; end = $end; reason = $reason } }
    }
  } catch {}
})
@{ os = ([string]$os.Caption + ' ' + [string]$os.Version); formFactor = $form; gpus = $gpus; drives = $physical; sleepEvents = $sleep; brightnessPct = $(if ($brightness.Count) { $brightness[0] } else { $null }); sampledAt = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() } | ConvertTo-Json -Depth 5 -Compress
