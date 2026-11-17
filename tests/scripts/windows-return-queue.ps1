#Requires -Version 7.2
param(
 [Parameter(Mandatory)][string]$BuildEvents,
 [Parameter(Mandatory)][string]$OutputDirectory,
 [Parameter(Mandatory)][string]$Rustc
)
$ErrorActionPreference='Stop'
if(-not $IsWindows){throw 'Windows is required'}
$output=(Resolve-Path -LiteralPath $OutputDirectory).ProviderPath
$events=@(Get-Content -LiteralPath $BuildEvents | Where-Object {$_.StartsWith('{')} | ForEach-Object {$_ | ConvertFrom-Json})
$arguments=@('--edition=2024','--test',(Join-Path $PSScriptRoot 'windows-return-queue.rs'),'-C','debuginfo=0','-o',"$output/return-queue-tests.exe")
foreach($package in @('windows','anyhow','log')){
 $matches=@($events | Where-Object {$_.reason -eq 'compiler-artifact' -and $_.target.name -eq $package -and ($package -ne 'windows' -or $_.package_id -match '#windows@0\.62\.2$')})
 $paths=@($matches | ForEach-Object {$_.filenames | Where-Object {$_ -like '*.rlib'}})
 if(-not $paths.Count){throw "Missing compiled dependency $package"}
 $path=$paths[-1]
 $arguments+=@('--extern',"$package=$path",'-L',"dependency=$(Split-Path -Parent $path)")
}
$root=Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$source=Get-Content -LiteralPath "$root/vendor/gpui-pre-windows/src/window.rs" -Raw
if($source -notmatch 'pub\(crate\) const WINDOW_CLASS_NAME: PCWSTR = w!\("Zed::Window"\);'){throw 'Queue test window class no longer matches production'}
& $Rustc @arguments 1> "$output/build.stdout.log" 2> "$output/build.stderr.log"
$code=$LASTEXITCODE
$code | Set-Content -LiteralPath "$output/build.exit.txt"
if($code -ne 0){throw 'Queue regression build failed'}
Write-Output "$output/return-queue-tests.exe"
