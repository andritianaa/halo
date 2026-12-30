# #960. Stage real MSVC runtime DLLs in a disposable tree without compiling or installing Halo notes.
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ("halo-package-" + [guid]::NewGuid().ToString('N'))
$oldExit = $global:LASTEXITCODE
$oldCI = $env:CI
$oldStrip = $env:CARGO_PROFILE_DIST_STRIP
if ($env:HALO_NOTES_GOOGLE_DESKTOP_SECRET) { throw 'Run in an isolated test shell without release credentials' }
function cargo {
    if ($args[0] -ne 'build') { throw 'Unexpected cargo command' }
    foreach ($file in 'halo_notes.exe', 'halo_shim.exe', 'halo_notes.pdb') {
        Set-Content -Path "target/dist/$file" -Value 'test fixture'
    }
    $global:LASTEXITCODE = 0
}
function New-HaloTestInstaller {
    $stage = ($args | Where-Object { $_ -like '/DAppSource=*' }).Substring(12)
    foreach ($dll in 'vcruntime140.dll','vcruntime140_1.dll') {
        if (!(Test-Path -LiteralPath (Join-Path $stage $dll))) { throw "Missing runtime $dll" }
    }
    Set-Content -LiteralPath (Join-Path $stage 'halo-notes-1.2.3-windows-x64-setup.exe') -Value 'fixture'
    $global:LASTEXITCODE = 0
}
try {
    New-Item -ItemType Directory -Path "$root/scripts","$root/target/dist" | Out-Null
    Copy-Item "$PSScriptRoot/package-windows.ps1" "$root/scripts"
    Set-Content -Path "$root/Cargo.toml" -Value 'version = "1.2.3"'
    Set-Content -Path "$root/LICENSE","$root/THIRD_PARTY.md" -Value 'fixture'
    $env:CI = 'true'
    $result = & "$root/scripts/package-windows.ps1" -Iscc New-HaloTestInstaller
    $output = Join-Path $root 'dist/windows/unsigned'
    $setup = Join-Path $output 'halo-notes-1.2.3-windows-x64-setup.exe'
    $portable = Join-Path $output 'halo-notes-1.2.3-windows-x64-portable.zip'
    Expand-Archive -LiteralPath $portable -DestinationPath "$root/unpacked"
    foreach ($dll in 'vcruntime140.dll','vcruntime140_1.dll') {
        $real = Get-ChildItem (Join-Path $env:VCToolsRedistDir "x64/Microsoft.VC*.CRT/$dll") | Select-Object -First 1
        if ((Get-FileHash "$root/unpacked/$dll").Hash -ne (Get-FileHash $real.FullName).Hash) { throw "Wrong $dll" }
        Write-Output "$dll OK"
    }
    foreach ($file in $setup,$portable) {
        if (!(Test-Path -LiteralPath $file) -or !(Test-Path -LiteralPath "$file.sha256")) { throw "Missing $file" }
    }
    if ($result -notcontains "unsigned installer: $setup") { throw "Unexpected installer path in $result" }
    if ($result -notcontains "unsigned portable: $portable") { throw "Unexpected portable path in $result" }
    Write-Output $result
} finally {
    $global:LASTEXITCODE = $oldExit
    $env:CI = $oldCI
    $env:CARGO_PROFILE_DIST_STRIP = $oldStrip
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
