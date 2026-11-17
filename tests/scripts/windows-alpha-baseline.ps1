#Requires -Version 7.2
param(
    [Parameter(Mandatory)][string]$Bundle,
    [Parameter(Mandatory)][ValidatePattern('^[A-Fa-f0-9]{64}$')][string]$ManifestSha256,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [Parameter(Mandatory)][string]$TemporaryDirectory,
    [ValidateRange(1, 50)][int]$CloseCyclesPerApp = 17,
    [string]$CorpusManifest,
    [string]$Python='python'
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
if (-not $IsWindows) { throw 'Windows is required' }
$bundlePath = (Resolve-Path -LiteralPath $Bundle).ProviderPath
$output = (Resolve-Path -LiteralPath $OutputDirectory).ProviderPath
$temporary = (Resolve-Path -LiteralPath $TemporaryDirectory).ProviderPath
function Assert-RealDirectory([string]$Path, [switch]$OutsideBundle) {
    for ($directory = [IO.DirectoryInfo]::new($Path); $directory; $directory = $directory.Parent) {
        if (-not $directory.Exists -or ($directory.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Use a real directory without a reparse point: $Path"
        }
        if ($OutsideBundle -and $directory.FullName.TrimEnd('\', '/') -eq $bundlePath.TrimEnd('\', '/')) {
            throw "Use a directory outside the candidate: $Path"
        }
    }
}
Assert-RealDirectory $bundlePath
Assert-RealDirectory $output -OutsideBundle
Assert-RealDirectory $temporary -OutsideBundle
$manifest = Join-Path $bundlePath 'package-manifest.json'
$kernel = Join-Path $bundlePath 'libreoffice/program'
$suite = Join-Path $output ('windows-alpha-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
$pwsh = (Get-Process -Id $PID).Path
$apps = [ordered]@{ doc = 'docx'; table = 'xlsx'; show = 'pptx' }
$required = @('ely-lok-worker.exe', 'libreoffice/program/mergedlo.dll', 'libreoffice/program/swlo.dll')
$required += @($apps.Keys | ForEach-Object { "ely-$_.exe" })

function Test-Bundle {
    if ((Get-FileHash -LiteralPath $manifest).Hash -ne $ManifestSha256) {
        throw 'Candidate manifest hash differs'
    }
    $index = Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json
    $entries = @{}
    foreach ($file in $index.files) {
        if ($entries.ContainsKey($file.path) -or $file.path -eq 'package-manifest.json') {
            throw "Invalid manifest entry: $($file.path)"
        }
        if ($file.path -match '^ely-[^/]+\.exe$' -and $file.path -notin $required) {
            throw "Application is outside the alpha inventory: $($file.path)"
        }
        $entries.Add($file.path, $file)
    }
    if ($entries.Count -ne $index.file_count) { throw 'Candidate file count differs' }
    $hashes = [ordered]@{}
    foreach ($path in $required) {
        if (-not $entries.ContainsKey($path)) { throw "Missing candidate component: $path" }
        $hashes[$path] = $entries[$path].sha256
    }
    foreach ($item in Get-ChildItem -LiteralPath $bundlePath -Force -Recurse) {
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Candidate contains a reparse point: $($item.Name)"
        }
        $relative = [IO.Path]::GetRelativePath($bundlePath, $item.FullName).Replace('\', '/')
        if ($relative -match '(^|/)(\.git|\.work|reference)(/|$)') {
            throw "Candidate contains local source or work data: $relative"
        }
        if ($item.PSIsContainer -or $relative -eq 'package-manifest.json') { continue }
        $entry = $entries[$relative]
        if (-not $entry -or $item.Length -ne $entry.bytes -or
            (Get-FileHash -LiteralPath $item.FullName).Hash -ne $entry.sha256) {
            throw "Candidate file differs: $relative"
        }
        $entries.Remove($relative)
    }
    if ($entries.Count) { throw "Missing candidate files: $($entries.Count)" }
    return $hashes
}

$hashes = Test-Bundle
New-Item -ItemType Directory -Path $suite | Out-Null
$report = [ordered]@{
    bundle = $bundlePath
    manifest_sha256 = $ManifestSha256.ToUpperInvariant()
    runner_sha256 = (Get-FileHash -LiteralPath $PSCommandPath).Hash
    components = $hashes
    requested_close_cycles_per_app = $CloseCyclesPerApp
    results = @()
    bundle_unchanged = $false
    automated_subset_passed = $false
}
if ($CorpusManifest) {
    $CorpusManifest = (Resolve-Path -LiteralPath $CorpusManifest).ProviderPath
    $report.corpus_manifest_sha256 = (Get-FileHash -LiteralPath $CorpusManifest).Hash
}
function Write-Report {
    $report | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath "$suite/baseline.json" -Encoding utf8
}

function Invoke-Case([string]$Name, [string]$Script, [string[]]$Arguments) {
    $folder = Join-Path $suite $Name
    New-Item -ItemType Directory -Path $folder | Out-Null
    $common = @('-BinaryDirectory', $bundlePath, '-KernelDirectory', $kernel)
    $casePaths = @('-OutputDirectory', $folder, '-TemporaryDirectory', $temporary)
    & $pwsh -NoProfile -File "$PSScriptRoot/$Script" @common @casePaths @Arguments 2>&1 |
        Tee-Object -FilePath "$folder/run.log" | Out-Host
    $code = $LASTEXITCODE
    $evidence = @(Get-ChildItem -LiteralPath $folder -Recurse -File -Filter results.json)
    $status = if ($code -eq 0 -and $evidence.Count -eq 1) { 'pass' } else { 'fail' }
    if ($CorpusManifest -and $code -eq 2 -and $evidence.Count -eq 1) { $status = 'review' }
    $result = [ordered]@{ name = $Name; status = $status; exit_code = $code; evidence = @($evidence.FullName) }
    if (-not $CorpusManifest -and $status -eq 'pass' -and $Script -eq 'windows-native-office-trial.ps1') {
        $check = @('-SuiteResult', $evidence[0].FullName, '-BinaryDirectory', $bundlePath,
            '-OutputFile', "$folder/lifetime.json")
        & $pwsh -NoProfile -File "$PSScriptRoot/windows-close-lifetime.ps1" @check 2>&1 |
            Tee-Object -FilePath "$folder/lifetime.log" | Out-Host
        $result.lifetime_exit_code = $LASTEXITCODE
        if ($result.lifetime_exit_code -ne 0) { $result.status = 'fail' }
    }
    $report.results += $result
    Write-Report
}

Write-Report
Write-Output "$suite/baseline.json"
if ($CorpusManifest) {
    Invoke-Case 'corpus' 'windows-native-office-trial.ps1' @('-CorpusManifest', $CorpusManifest, '-Python', $Python)
} else {
    foreach ($app in $apps.Keys) {
        Invoke-Case "$app-save" 'windows-native-office-trial.ps1' @('-Applications', $app)
    }
    foreach ($app in @('doc', 'table')) {
        Invoke-Case "$app-recovery" 'windows-native-recovery-trial.ps1' @('-Application', $app)
    }
    foreach ($app in $apps.Keys) {
        $seed = Join-Path $PSScriptRoot "../../packaging/windows/new/new.$($apps[$app])"
        for ($start = 0; $start -lt $CloseCyclesPerApp; $start += 10) {
            $cycles = [Math]::Min(10, $CloseCyclesPerApp - $start)
            $name = "$app-close-$($start + 1)"
            $input = Join-Path $suite "$name.$($apps[$app])"
            Copy-Item -LiteralPath $seed -Destination $input
            Invoke-Case $name 'windows-close-probe.ps1' @(
                '-InputFile', $input, '-Application', "ely-$app", '-Cycles', "$cycles"
            )
        }
    }
}

try {
    $null = Test-Bundle
    $report.bundle_unchanged = $true
    if ($CorpusManifest -and (Get-FileHash -LiteralPath $CorpusManifest).Hash -ne $report.corpus_manifest_sha256) {
        throw 'Corpus manifest changed during the trial'
    }
    $report.automated_subset_passed = @($report.results | Where-Object status -ne 'pass').Count -eq 0
} finally {
    Write-Report
}
if ($CorpusManifest -and $report.results[0].status -eq 'review') { exit 2 }
if (-not $report.automated_subset_passed) { exit 1 }
