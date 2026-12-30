param(
    [ValidateSet(50, 20)][int]$Threshold = 50,
    [ValidateSet('Codex', 'Claude')][string]$Provider = 'Codex'
)

$repoRoot = Split-Path $PSScriptRoot -Parent
$appCandidates = @(
    (Join-Path $repoRoot 'rust\target\dev-run\Halo.exe'),
    (Join-Path $repoRoot 'rust\target\dev-fast\Halo.exe'),
    (Join-Path $repoRoot 'rust\target\x86_64-pc-windows-msvc\dev-fast\Halo.exe'),
    (Join-Path $repoRoot 'rust\target\release\Halo.exe'),
    (Join-Path $repoRoot 'rust\target\x86_64-pc-windows-msvc\release\Halo.exe'),
    (Join-Path $repoRoot 'rust\target\debug\Halo.exe'),
    (Join-Path $repoRoot 'rust\target\x86_64-pc-windows-msvc\debug\Halo.exe')
)

$appPath = $appCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
if (-not $appPath) {
    throw 'Build and start the updated Halo app first (.\scripts\r.ps1).'
}

$binaryTicks = (Get-Item -LiteralPath $appPath).LastWriteTimeUtc.Ticks
foreach ($sourceDir in @(
    (Join-Path $repoRoot 'rust\crates\vnotch-app\src'),
    (Join-Path $repoRoot 'rust\crates\vnotch-core\src\ai_usage')
)) {
    if (-not (Test-Path -LiteralPath $sourceDir -PathType Container)) { continue }
    $newer = Get-ChildItem -LiteralPath $sourceDir -Filter '*.rs' -Recurse -File |
        Where-Object { $_.LastWriteTimeUtc.Ticks -gt $binaryTicks } |
        Select-Object -First 1
    if ($newer) {
        throw 'The app binary predates the quota preview code. Build and restart Halo first (.\scripts\r.ps1); no dialog was opened.'
    }
}

$previewProcess = Start-Process -FilePath $appPath -ArgumentList @('--preview-quota', "$Threshold", $Provider) -WindowStyle Hidden -PassThru -Wait
if ($previewProcess.ExitCode -ne 0) {
    throw 'The updated Halo app must be running. No preview was accepted; no Windows notification was sent.'
}
Write-Host "$Provider quota preview accepted. It appears when the notch is visible and collapsed."
