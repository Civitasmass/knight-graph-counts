# Re-run the n=7 and n=8 DP programs while sampling peak working set (final logs for RESULT.md).
$dir = 'F:\git\bussiness-test\indep\mm'
$jobs = @(
  @{ name = 'dp_b_n7'; exe = "$dir\dp_b.exe"; args = '7' },
  @{ name = 'dp_b_n8'; exe = "$dir\dp_b.exe"; args = '8' },
  @{ name = 'dp_a_n7'; exe = "$dir\dp_a_sq.exe"; args = '7' },
  @{ name = 'dp_a_n8'; exe = "$dir\dp_a_sq.exe"; args = '8' }
)
foreach ($j in $jobs) {
  $out = "$dir\final_$($j.name).out.txt"
  $err = "$dir\final_$($j.name).err.txt"
  $sw = [Diagnostics.Stopwatch]::StartNew()
  $p = Start-Process -FilePath $j.exe -ArgumentList $j.args -PassThru -NoNewWindow -RedirectStandardOutput $out -RedirectStandardError $err
  $peak = 0
  while (-not $p.HasExited) {
    try { $p.Refresh(); if ($p.PeakWorkingSet64 -gt $peak) { $peak = $p.PeakWorkingSet64 } } catch {}
    Start-Sleep -Milliseconds 300
  }
  $sw.Stop()
  $line = "{0}: exit={1} wall={2:N1}s peakWS={3:N2}GB" -f $j.name, $p.ExitCode, $sw.Elapsed.TotalSeconds, ($peak / 1GB)
  Add-Content -Path "$dir\final_summary.txt" -Value $line
}
