# Run by an app that closed for its update: has the SYSTEM task install it, then opens the app again.
# Every value comes from the environment, so none is ever read as code.
$end = (Get-Date).AddMinutes(10)
for ($i = 0; (Get-Date) -lt $end; $i++) {
    # Again every minute: the task ignores a start while it is still busy with another app.
    if ($i % 12 -eq 0) { schtasks.exe /Run /TN $env:SUITE_TASK | Out-Null }
    Start-Sleep -Seconds 5
    $now = (Get-ItemProperty "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$env:SUITE_APP").DisplayVersion
    if ($now -and $now -ne $env:SUITE_OLD) { Start-Sleep -Seconds 5; break }
}
# Not installed after ten minutes: the old version comes back.
if (-not (Get-Process | Where-Object Path -eq $env:SUITE_EXE)) {
    if ($env:SUITE_HIDDEN) { Start-Process $env:SUITE_EXE -ArgumentList '--hidden' } else { Start-Process $env:SUITE_EXE }
}
