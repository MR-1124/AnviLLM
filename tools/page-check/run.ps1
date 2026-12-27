# Runs page-check.exe and adds the names that Windows knows for the addresses it lists. No model,
# no AnviLLM, nothing installed.
#   powershell -ExecutionPolicy Bypass -File run.ps1
$here = $PSScriptRoot
$out = Join-Path $here "results"
New-Item -ItemType Directory -Force $out | Out-Null
$log = Join-Path $out "result.txt"
$env:RUST_BACKTRACE = "1"
$test = Start-Process -FilePath (Join-Path $here "page-check.exe") -ArgumentList "`"$out`"" -NoNewWindow -PassThru -RedirectStandardOutput $log -RedirectStandardError (Join-Path $out "problems.txt")
$handle = $test.Handle
# The names are only kept for a short time, so they are collected during the test.
$names = @{}
while (-not $test.HasExited) {
    Get-DnsClientCache -ErrorAction SilentlyContinue | Where-Object { $_.Data } | ForEach-Object {
        if (-not $names["$($_.Data)"]) { $names["$($_.Data)"] = @{} }
        $names["$($_.Data)"]["$($_.Entry)"] = $true
    }
    Start-Sleep -Milliseconds 700
}
$test.WaitForExit()
# Only for addresses that the hidden browser has called. Names of anything else are not written down.
$found = Select-String -Path $log -Pattern "CONNECTION (\S+):\d+ " | ForEach-Object { $_.Matches[0].Groups[1].Value } | Sort-Object -Unique
$lines = @("", "Names of these addresses:")
foreach ($address in $found) {
    $known = if ($names[$address]) { $names[$address].Keys -join ", " } else { "not known" }
    $lines += "  ${address}: $known"
}
$lines += "exit code: $($test.ExitCode)"
$lines | Add-Content $log -Encoding UTF8
Get-Content $log -Encoding UTF8
