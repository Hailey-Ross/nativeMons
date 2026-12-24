# Checks events.ps1 on events-sample.jsonl (the launcher's own format, kept equal by nm-core's test_events tests).
#   pwsh tests/stable-check/events-test.ps1   (exit code 0 when all pass)
. (Join-Path $PSScriptRoot 'events.ps1')
$ev = Read-Events (Join-Path $PSScriptRoot 'events-sample.jsonl')
$fails = 0
function Check([string]$name, $ok) { if ($ok) { "PASS $name" } else { "FAIL $name"; $script:fails++ } }
Check 'reads every line' ($ev.Count -eq 6)
Check 'booleans and nulls read' ($ev[1].ok -eq $true -and $null -eq $ev[1].problem)
Check 'check, backup, change in order' ($null -eq (Find-EventOrder $ev @('job_start job=sync', 'save_check ok=true', 'backup', 'job_end job=sync result=changed')))
Check 'choices with |' ($null -eq (Find-EventOrder $ev @('backup new=false reason=fulldex|before-sync')))
Check 'wrong order is caught' ((Find-EventOrder $ev @('job_end', 'job_start')) -eq 'job_start')
Check 'a value that never shows is caught' ((Find-EventOrder $ev @('save_check ok=false')) -eq 'save_check ok=false')
Check 'a missing log reads as no events' (@(Read-Events (Join-Path $PSScriptRoot 'no-such-file.jsonl')).Count -eq 0)
exit $fails
