$exe = $args[0]
$rest = @($args | Select-Object -Skip 1)
$log = Join-Path $env:TEMP 'ely-last.log'
& $exe @rest *> $log
$code = $LASTEXITCODE
Select-String -Path $log -Pattern 'FAILED|panicked|^error' | Select-Object -First 30 | ForEach-Object Line
'--- tail ---'
Get-Content $log -Tail 30
"exit $code; log $log"
exit $code
