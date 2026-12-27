# Gets NVIDIA's compiler for graphics card code from CUDA 12, the last one for GTX 10 cards, into a folder. It is
# needed only for making their code (package-strata.ps1), and is never packed. From NVIDIA's own package on
# PyPI, 76 MB, always the same version, and checked.
#
# Usage: .\get-nvrtc12.ps1 <folder>     It prints the path of the DLL.
param([Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

$from = "https://files.pythonhosted.org/packages/52/de/823919be3b9d0ccbf1f784035423c5f18f4267fb0123558d58b813c6ec86/nvidia_cuda_nvrtc_cu12-12.9.86-py3-none-win_amd64.whl"
$hash = "72972ebdcf504d69462d3bcd67e7b81edd25d0fb85a2c46d3ea3517666636349"
$wanted = "nvrtc-builtins64_129.dll", "nvrtc64_120_0.dll"
$dll = Join-Path $Folder $wanted[1]

if (-not (Test-Path $dll)) {
    New-Item -ItemType Directory -Force $Folder | Out-Null
    $package = Join-Path $Folder "nvrtc12.zip"
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    Invoke-WebRequest $from -OutFile $package -UseBasicParsing
    if ((Get-FileHash $package -Algorithm SHA256).Hash -ne $hash) { throw "$package is not the file that was expected" }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path $package).Path)
    try {
        # The DLL itself comes last, so that it is there only when everything is.
        foreach ($name in $wanted) {
            $entry = $zip.Entries | Where-Object Name -eq $name
            $half = Join-Path (Resolve-Path $Folder).Path "$name.half"
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $half, $true)
            Move-Item -Force $half (Join-Path $Folder $name)
        }
    } finally { $zip.Dispose() }
    Remove-Item $package
}
(Resolve-Path $dll).Path
