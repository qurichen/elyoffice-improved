#Requires -Version 7.2
param(
    [Parameter(Mandatory)][string]$Python,
    [Parameter(Mandatory)][string]$RuntimeDirectory,
    [switch]$TextDetection,
    [switch]$Configure
)
$ErrorActionPreference = 'Stop'
$runtime = [IO.Path]::GetFullPath($RuntimeDirectory)
if (Test-Path -LiteralPath $runtime) { throw 'Choose a new, empty runtime directory; existing runtimes are preserved.' }
& $Python -m venv $runtime
if ($LASTEXITCODE -ne 0) { throw 'Python environment creation failed' }
$interpreter = Join-Path $runtime 'Scripts/python.exe'
& $interpreter -m pip install --requirement "$PSScriptRoot/file-marks/requirements.txt"
if ($LASTEXITCODE -ne 0) { throw 'Dependency installation failed; runtime not configured.' }
if ($TextDetection) {
    & $interpreter -m pip install torch==2.15.0+cpu --index-url https://download.pytorch.org/whl/cpu
    if ($LASTEXITCODE -ne 0) { throw 'Text detector installation failed; runtime not configured.' }
    $assets = Join-Path $runtime 'assets/gpt2'
    New-Item -ItemType Directory -Path $assets -Force | Out-Null
    $target = Join-Path $assets 'tokenizer.json'
    Invoke-WebRequest -Uri 'https://huggingface.co/openai-community/gpt2/resolve/607a30d783dfa663caf39e06633721c8d4cfcd7e/tokenizer.json' -OutFile $target
    if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne '8414cab924d8b9b33013f0d221c5862f365ee9be39c5c2bfae8a5a9e970478a6') {
        throw 'Tokenizer checksum mismatch; runtime not configured.'
    }
}
& $interpreter -B -c 'import pikepdf,lxml,PIL,numpy,pywt,cv2,olefile,c2pa,tokenizers,rapidocr_onnxruntime,onnxruntime'
if ($LASTEXITCODE -ne 0) { throw 'Runtime import check failed; not configured.' }
if ($Configure) {
    $directory = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'ElyOffice/ely-doc'
    New-Item -ItemType Directory -Path $directory -Force | Out-Null
    $config = Join-Path $directory 'file-marks-runtime.json'
    if (Test-Path -LiteralPath $config) { throw 'Existing configuration preserved; edit it explicitly to switch runtimes.' }
    @{python=$interpreter} | ConvertTo-Json | Set-Content -LiteralPath $config -Encoding utf8NoBOM
}
Write-Output 'Local runtime ready. Inspection performs no dependency/model downloads.'
