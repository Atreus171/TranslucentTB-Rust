param([int]$Seconds = 15, [string]$Output)
$ErrorActionPreference = 'Stop'
if ($Seconds -lt 1 -or $Seconds -gt 300) { throw 'Seconds must be 1..300' }
$process = Get-Process -Name 'Translucent TB Rust' -ErrorAction Stop | Select-Object -First 1
$id = $process.Id
$start = $process.TotalProcessorTime
$watch = [Diagnostics.Stopwatch]::StartNew()
Start-Sleep -Seconds $Seconds
$process = Get-Process -Id $id -ErrorAction Stop
$elapsed = $watch.Elapsed.TotalSeconds
$cpu = ($process.TotalProcessorTime - $start).TotalSeconds
$report = [ordered]@{
    Timestamp = [DateTime]::UtcNow.ToString('o')
    PID = $id
    Executable = $process.Path
    SampleSeconds = [Math]::Round($elapsed,3)
    CPUSeconds = $cpu
    OneCoreCPUPercent = [Math]::Round(100*$cpu/$elapsed,4)
    WorkingSetMiB = [Math]::Round($process.WorkingSet64/1MB,2)
    PrivateMiB = [Math]::Round($process.PrivateMemorySize64/1MB,2)
    Threads = $process.Threads.Count
    Handles = $process.HandleCount
    Note = 'Controller only; excludes Explorer, GPU and DWM. No working-set trimming.'
}
$json = $report | ConvertTo-Json
$json
if ($Output) { [IO.File]::WriteAllText($Output,$json) }
