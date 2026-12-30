# #978 / #979. Run with Windows PowerShell 5.1. No real library, clipboard or shell pipe.
param([Parameter(Mandatory=$true)][string]$Binary, [switch]$Baseline)
$ErrorActionPreference = 'Stop'
$Binary = (Resolve-Path -LiteralPath $Binary).Path
$utf8 = New-Object System.Text.UTF8Encoding($false, $true)
$root = Join-Path ([IO.Path]::GetTempPath()) ("halo-cli-" + [guid]::NewGuid().ToString('N'))
$lib = Join-Path $root 'notes'
[void][IO.Directory]::CreateDirectory($lib)
function Invoke-HaloFixture([string]$Command) {
    $info = New-Object System.Diagnostics.ProcessStartInfo
    $info.FileName = $Binary
    $info.WorkingDirectory = $root
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $info.StandardOutputEncoding = $utf8
    $info.StandardErrorEncoding = $utf8
    $info.EnvironmentVariables['HALO_NOTES_HOME'] = $lib
    $info.EnvironmentVariables['HALO_NOTES_CLOUD_HOME'] = Join-Path $root 'cloud'
    $info.EnvironmentVariables['HALO_NOTES_NO_TELEMETRY'] = '1'
    $info.EnvironmentVariables['RAYON_NUM_THREADS'] = '1'
    $info.Arguments = '--cli --library "' + $lib + '" ' + $Command
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $proc = [Diagnostics.Process]::Start($info)
    try {
        $output = $proc.StandardOutput.ReadToEndAsync()
        $errors = $proc.StandardError.ReadToEndAsync()
        if (!$proc.WaitForExit(60000)) { $proc.Kill(); throw "Timed out $Command" }
        if ($proc.ExitCode -ne 0) { throw "$Command failed $($errors.Result)" }
        $watch.Stop()
        return @{ ms=$watch.ElapsedMilliseconds; text=$output.Result; bytes=$utf8.GetByteCount($output.Result) }
    } finally { $proc.Dispose() }
}
try {
    foreach ($n in 0..719) {
        $body = "## Milestone $n" + [Environment]::NewLine + [Environment]::NewLine
        foreach ($i in 1..8) { $body += "Quarterly budget plan $i for team $n." + [Environment]::NewLine + [Environment]::NewLine }
        [IO.File]::WriteAllText((Join-Path $lib "Review $n.md"),$body,$utf8)
    }
    $stats = [ordered]@{ powershell=$PSVersionTable.PSVersion.ToString(); documents=720; baseline=[bool]$Baseline }
    foreach ($op in 'outline','read','find') {
        $query = if ($op -eq 'find') { 'budget' } else { '"Review 719.md"' }
        $times = @()
        foreach ($trial in 1..6) {
            $sample = Invoke-HaloFixture "$op $query"
            $expected = if ($op -eq 'find') { '720 documents match' } else { 'Milestone 719' }
            if (!$sample.text.Contains($expected)) { throw "Missing $expected" }
            $times += $sample.ms
        }
        $stats[$op] = @{ first_ms=$times[0]; median_ms=($times[1..5] | Sort-Object)[2]; bytes=$sample.bytes }
    }
    $section = Invoke-HaloFixture 'blocks "Review 719.md#Milestone 719" --section --grep budget --json'
    $stats.section_blocks = ($section.text | ConvertFrom-Json).blocks.Count
    $stats.skill_bytes = (Invoke-HaloFixture 'skill').bytes
    if (!$Baseline) {
        if (!$sample.text.Contains('6 more blocks match')) { throw 'Search summary missing' }
        if ($stats.section_blocks -ne 8) { throw 'Missing section blocks' }
        $stats.compact_bytes = (Invoke-HaloFixture 'skill --compact').bytes
        if ($stats.compact_bytes -ge $stats.skill_bytes / 2) { throw 'Expected compact guide' }
        $file = Join-Path $root '带 空格.md'
        $text = '中文 "引号" 和 ' + [char]96 + 'x' + [char]96 + ' 🖋️'
        [IO.File]::WriteAllText($file,([char]0xfeff).ToString() + '## 日程' + [Environment]::NewLine + [Environment]::NewLine + $text,$utf8)
        $null = Invoke-HaloFixture 'new 计划 --kind md --md-file "带 空格.md"'
        [IO.File]::WriteAllText($file,'第二段',$utf8)
        $null = Invoke-HaloFixture 'insert 计划.md --end --md-file "带 空格.md"'
        $read = (Invoke-HaloFixture 'read 计划.md').text
        if (!$read.Contains($text) -or !$read.Contains('第二段')) { throw 'Unicode input changed' }
        [IO.File]::WriteAllText($file,'已定稿',$utf8)
        $null = Invoke-HaloFixture 'replace 计划.md#日程 --section --md-file "带 空格.md"'
        if ((Invoke-HaloFixture 'read 计划.md').text.Trim() -ne '已定稿') { throw 'Replacement failed' }
    }
    $stats | ConvertTo-Json
} finally { [IO.Directory]::Delete($root,$true) }
