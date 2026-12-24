# The launcher's test event log (NATIVEMONS_TEST_EVENTS): one JSON object per line. Dot-sourced by stable-check.ps1.

function Read-Events([string]$file) {
  if (-not (Test-Path -LiteralPath $file)) { return @() }
  @(Get-Content -LiteralPath $file -Encoding UTF8 | Where-Object { $_.Trim() } | ForEach-Object { $_ | ConvertFrom-Json })
}

# Whether events match the steps in order (others may come between). A step is "event key=value ...", and a value
# may list choices with "|" (result=kept|conflict). Returns $null when all are found, else the first step missing.
function Find-EventOrder($events, [string[]]$steps) {
  $events = @($events); $i = 0
  foreach ($step in $steps) {
    $parts = @($step -split '\s+' | Where-Object { $_ })
    $want = @{}; foreach ($p in @($parts | Select-Object -Skip 1)) { $k, $v = $p -split '=', 2; $want[$k] = @($v -split '\|') }
    $found = $false
    while ($i -lt $events.Count) {
      $e = $events[$i]; $i++
      if ($e.event -ne $parts[0]) { continue }
      $ok = $true
      foreach ($k in $want.Keys) { $v = $e.$k; $s = if ($v -is [bool]) { "$v".ToLowerInvariant() } else { "$v" }; if ($want[$k] -notcontains $s) { $ok = $false; break } }
      if ($ok) { $found = $true; break }
    }
    if (-not $found) { return $step }
  }
  $null
}
