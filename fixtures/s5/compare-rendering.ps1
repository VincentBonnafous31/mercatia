param(
    [Parameter(Mandatory)] [string]$Directory,
    [Parameter(Mandatory)] [string]$Data,
    [Parameter(Mandatory)] [string]$Executable,
    [Parameter(Mandatory)] [string]$Python,
    [string]$PresentMon,
    [switch]$CaptureWorker,
    [switch]$ApplicationOnly,
    [switch]$QualifyFirst,
    [ValidatePattern('^(s5|geometry|textures|hybrid)(,(s5|geometry|textures|hybrid))*$')]
    [string]$ModeList = 's5,geometry,textures,hybrid'
)
$ErrorActionPreference = 'Stop'
$resultRoot = (Resolve-Path -LiteralPath $Directory).Path
$collector = Join-Path $PSScriptRoot 'capture-presentmon.ps1'
$converter = Join-Path $PSScriptRoot 'correlate_presentmon.py'
$dataRoot = (Resolve-Path -LiteralPath $Data).Path
$demoPath = (Resolve-Path -LiteralPath $Executable).Path
$pythonPath = (Resolve-Path -LiteralPath $Python).Path
$modes = $ModeList -split ','
if (($modes | Select-Object -Unique).Count -ne $modes.Count) { throw 'Duplicate render mode' }
if ($QualifyFirst -and $ApplicationOnly) { throw 'Qualification requires a presentation capture' }
$stages = if ($QualifyFirst) { @('calibration') + $modes } else { $modes }
if (-not $ApplicationOnly) {
    $instrumentPath = (Resolve-Path -LiteralPath $PresentMon).Path
}

if ($CaptureWorker) {
    foreach ($mode in $stages) {
        $modeRoot = Join-Path $resultRoot $mode
        $requested = Join-Path $modeRoot 'request-capture'
        $deadline = [Diagnostics.Stopwatch]::StartNew()
        while (-not (Test-Path -LiteralPath $requested)) {
            if ($deadline.Elapsed.TotalSeconds -ge 120) { throw "No capture request for $mode" }
            Start-Sleep -Milliseconds 250
        }
        powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File $collector -Directory $modeRoot -PresentMon $instrumentPath
        if ($LASTEXITCODE -ne 0) { throw "Capture failed for $mode" }
    }
    exit 0
}

if (Get-ChildItem -LiteralPath $resultRoot -Force) { throw 'Output directory must be empty' }
foreach ($mode in $stages) { New-Item -ItemType Directory -Path (Join-Path $resultRoot $mode) | Out-Null }
$display = Get-CimInstance Win32_VideoController |
    Select-Object Name, DriverVersion, CurrentHorizontalResolution, CurrentVerticalResolution, CurrentRefreshRate
$configuration = [ordered]@{
    executable_sha256 = (Get-FileHash -LiteralPath $demoPath -Algorithm SHA256).Hash
    data_manifest_sha256 = (Get-FileHash -LiteralPath (Join-Path $dataRoot 'manifest.json') -Algorithm SHA256).Hash
    source_diff = (git status --porcelain --untracked-files=no)
    base_commit = (git rev-parse HEAD)
    displays = @($display)
    modes = $Modes
    cache_start = 'empty per mode; reused for subsequent passages within a profile'
    application_only = [bool]$ApplicationOnly
    qualification_first = [bool]$QualifyFirst
}
$configuration | ConvertTo-Json -Depth 6 | Set-Content -Encoding UTF8 (Join-Path $resultRoot 'comparison.json')

if (-not $ApplicationOnly) {
    $workerArgs = @('-NoProfile','-ExecutionPolicy','RemoteSigned','-File',('"{0}"' -f $PSCommandPath),
        '-Directory',('"{0}"' -f $resultRoot),'-Data',('"{0}"' -f $dataRoot),
        '-Executable',('"{0}"' -f $demoPath),'-Python',('"{0}"' -f $pythonPath),
        '-PresentMon',('"{0}"' -f $instrumentPath),'-CaptureWorker','-ModeList',$ModeList)
    if ($QualifyFirst) { $workerArgs += '-QualifyFirst' }
    $worker = Start-Process -FilePath 'powershell.exe' -WindowStyle Hidden -Verb RunAs -ArgumentList $workerArgs -PassThru
}
foreach ($mode in $stages) {
    $modeRoot = Join-Path $resultRoot $mode
    $run = Join-Path $modeRoot 'run'
    if (-not $ApplicationOnly) {
        New-Item -ItemType File -Path (Join-Path $modeRoot 'request-capture') | Out-Null
        $deadline = [Diagnostics.Stopwatch]::StartNew()
        while (-not (Test-Path -LiteralPath (Join-Path $modeRoot 'etw-ready.json'))) {
            if ($worker.HasExited -or $deadline.Elapsed.TotalSeconds -ge 40) { throw "Capture unavailable for $mode" }
            Start-Sleep -Milliseconds 250
        }
    }
    try {
        if ($mode -eq 'calibration') {
            & $demoPath calibrate-presentation --data $dataRoot --cache (Join-Path $modeRoot 'cache') --output $run
            if ($LASTEXITCODE -ne 0) { throw 'Presentation qualification replay failed' }
        } else {
            & $demoPath run --data $dataRoot --cache (Join-Path $modeRoot 'cache') --output $run --render-mode $mode
        }
        if ($LASTEXITCODE -ne 0) {
            "Mercatia exited with code $LASTEXITCODE" | Set-Content -Encoding UTF8 (Join-Path $modeRoot 'application-error.txt')
            Write-Warning "Mercatia failed for $mode. Preserving partial observations."
        }
    } finally {
        if (-not $ApplicationOnly) { New-Item -ItemType File -Path (Join-Path $modeRoot 'application-closed') | Out-Null }
    }
    if (-not $ApplicationOnly) {
        $status = Join-Path $modeRoot 'etw-status.json'
        $deadline = [Diagnostics.Stopwatch]::StartNew()
        while (-not (Test-Path -LiteralPath $status)) {
            if ($worker.HasExited -or $deadline.Elapsed.TotalSeconds -ge 30) { throw "Capture status unavailable for $mode" }
            Start-Sleep -Milliseconds 250
        }
        Copy-Item -LiteralPath (Join-Path $modeRoot 'presentmon.csv'),$status -Destination $run
        $converterArgs = @($run,(Join-Path $run 'presentmon.csv'),'--etw-status',(Join-Path $run 'etw-status.json'))
        if ($mode -eq 'calibration') { $converterArgs += @('--pass','B-1','--navigation-only') }
        & $pythonPath $converter @converterArgs
        if ($mode -eq 'calibration') {
            if ($LASTEXITCODE -ne 0) { throw 'Presentation qualification failed. The campaign was not started.' }
            Write-Output 'Presentation qualification passed.'
            continue
        }
        if ($LASTEXITCODE -ne 0) { Write-Warning "At least one correlation failed for $mode. Consult the report." }
    }
    if (Test-Path -LiteralPath (Join-Path $run 'manifest.json')) {
        & $demoPath report --input $run | Set-Content -Encoding UTF8 (Join-Path $modeRoot 'report.json')
        if ($LASTEXITCODE -ne 0) { Write-Warning "Reporting failed for $mode" }
    }
}
