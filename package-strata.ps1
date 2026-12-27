# Puts the built window with RustingStrata and everything it needs into one folder that can be started as it is.
# It then needs no CUDA toolkit: the compiler for the card's code lies beside the program.
#
# Usage: .\package-strata.ps1 <folder> [<first GGUF file> [<mmproj GGUF file, for pictures>]]
# Without a model file it makes no settings, and the window asks for a model. Installers are made from such a folder.
param([Parameter(Mandatory)][string]$Folder, [string]$Model, [string]$Pictures,
    [string]$Program = "target-strata\strata\anvillm-gui.exe", [string]$Tuner = "target-tune\release\anvillm-tune.exe")
$ErrorActionPreference = "Stop"

New-Item -ItemType Directory -Force $Folder | Out-Null
Copy-Item (Join-Path $PSScriptRoot $Program) (Join-Path $Folder "anvillm-gui.exe")
$cuda = if ($env:CUDA_PATH) { $env:CUDA_PATH } else {
    (Get-ChildItem "C:\Program Files\NVIDIA GPU Computing Toolkit\CUDA" -Directory | Sort-Object Name | Select-Object -Last 1).FullName
}
# Auto tune. Without it the window shows no button for it.
$tune = Join-Path $PSScriptRoot $Tuner
if (Test-Path $tune) { Copy-Item $tune $Folder } else { Write-Warning "No Auto tune: $Tuner was not built" }
foreach ($name in "nvrtc64_*_0.dll", "nvrtc-builtins64_*.dll") {
    $files = @(Get-ChildItem (Join-Path $cuda "bin\x64\$name"))
    if (-not $files) { throw "$name is not in the CUDA toolkit" }
    $files | Copy-Item -Destination $Folder
}
# The licenses have to go along with every copy of the program.
Copy-Item (Join-Path $PSScriptRoot "LICENSE") (Join-Path $Folder "LICENSE.txt")
$strata = Join-Path $PSScriptRoot "engine-strata"
Copy-Item (Join-Path $strata "vendor\rusting_strata\LICENSE.md") (Join-Path $Folder "RUSTINGSTRATA-LICENSE.md")
Copy-Item (Join-Path $strata "CHANGES-TO-RUSTINGSTRATA.md") $Folder
$settings = Join-Path $Folder "anvillm-model.json"
if ($Model -and -not (Test-Path $settings)) {
    $json = [ordered]@{ name = "Qwen4 35B-A3B"; model = (Resolve-Path $Model).Path }
    if ($Pictures) { $json.pictures = (Resolve-Path $Pictures).Path }
    # Without the mark at the start that Windows PowerShell would add.
    [IO.File]::WriteAllText([IO.Path]::GetFullPath($settings), ($json | ConvertTo-Json))
}
Get-ChildItem $Folder | Select-Object Name, Length
