# Makes an installer (.msi) out of a folder from package-strata.ps1, with nothing but what is in Windows.
# It installs for one user and needs no administrator rights. No model and no settings go into it.
# The choice of the folder is in installer\folder.ps1, the desktop icon in installer\desktop.ps1,
# and the pages are in installer\parts.ps1, installer\pages.ps1 and installer\uninstall.ps1.
#
# Usage: .\make-installer.ps1 <folder> <new .msi file>
param([Parameter(Mandatory)][string]$Folder, [Parameter(Mandatory)][string]$Installer)
$ErrorActionPreference = "Stop"

# A newer installer finds the older version by this. It must never change.
$upgradeCode = "{7B0E6C52-3C1D-4E0B-9C5A-52A1D0F4E8B7}"
# Everything belongs to one component. New files may join it, because an update takes the old version out first.
$component = "{E1F3A7D4-9A56-4B7C-8F0E-6D2B1C94A3E5}"
$maker = "r00tw00t"

$Folder = (Resolve-Path $Folder).Path
$Installer = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Installer)
if (Test-Path $Installer) { throw "$Installer is there already" }
$files = @(Get-ChildItem $Folder -File | Where-Object Name -ne "anvillm-model.json" | Sort-Object Name)
foreach ($name in "anvillm-gui.exe", "LICENSE.txt", "RUSTINGSTRATA-LICENSE.md") {
    if ($files.Name -notcontains $name) { throw "$name is not in $Folder" }
}
if (-not ($files | Where-Object Name -like "card-*.cubin")) {
    Write-Warning "No finished code for graphics cards in $Folder. Every first start will take about 5 minutes (package-strata.ps1)"
}
if ($files | Where-Object Extension -eq ".gguf") { throw "There is a model in $Folder" }
$details = (Get-Item (Join-Path $Folder "anvillm-gui.exe")).VersionInfo
$version = "{0}.{1}.{2}" -f $details.FileMajorPart, $details.FileMinorPart, $details.FileBuildPart

# --- The files, packed into one cabinet under short keys. ---
$work = Join-Path ([IO.Path]::GetTempPath()) ("anvillm-installer-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory $work | Out-Null
$list = @(".Set CabinetNameTemplate=files.cab", ".Set DiskDirectoryTemplate=`"$work`"", ".Set MaxDiskSize=0",
    ".Set Cabinet=on", ".Set Compress=on", ".Set CompressionType=LZX", ".Set CompressionMemory=21",
    ".Set RptFileName=`"$work\report.txt`"", ".Set InfFileName=`"$work\files.inf`"")
for ($i = 0; $i -lt $files.Count; $i++) { $list += "`"$($files[$i].FullName)`" F$($i + 1)" }
Set-Content "$work\files.ddf" $list -Encoding Default
& "$env:SystemRoot\System32\makecab.exe" /V0 /F "$work\files.ddf" | Out-Null
if ($LASTEXITCODE) { throw "makecab failed, see $work" }

# --- The database that Windows Installer reads. ---
$windows = New-Object -ComObject WindowsInstaller.Installer
function Use-Member($thing, [string]$name, [string]$kind, $values) {
    , $thing.GetType().InvokeMember($name, $kind, $null, $thing, $values)
}
$database = Use-Member $windows "OpenDatabase" "InvokeMethod" @($Installer, 3)
function Invoke-Sql([string]$sql, $record) {
    $view = Use-Member $database "OpenView" "InvokeMethod" @($sql)
    if ($record) { Use-Member $view "Execute" "InvokeMethod" @($record) | Out-Null }
    else { Use-Member $view "Execute" "InvokeMethod" $null | Out-Null }
    Use-Member $view "Close" "InvokeMethod" $null | Out-Null
}
# Numbers go in as numbers, and $null stays empty.
function Add-Row([string]$table, [string[]]$columns, [object[]]$values) {
    $record = Use-Member $windows "CreateRecord" "InvokeMethod" @($values.Count)
    for ($i = 0; $i -lt $values.Count; $i++) {
        if ($null -eq $values[$i]) { continue }
        $kind = if ($values[$i] -is [int]) { "IntegerData" } else { "StringData" }
        Use-Member $record $kind "SetProperty" @(($i + 1), $values[$i]) | Out-Null
    }
    $names = ($columns | ForEach-Object { "``$_``" }) -join ","
    Invoke-Sql "INSERT INTO ``$table`` ($names) VALUES ($((@('?') * $values.Count) -join ','))" $record
}
function Add-Stream([string]$table, [string]$name, [string]$path) {
    $record = Use-Member $windows "CreateRecord" "InvokeMethod" @(2)
    Use-Member $record "StringData" "SetProperty" @(1, $name) | Out-Null
    Use-Member $record "SetStream" "InvokeMethod" @(2, $path) | Out-Null
    Invoke-Sql "INSERT INTO ``$table`` (``Name``,``Data``) VALUES (?,?)" $record
}

$tables = @(
    "Property (Property CHAR(72) NOT NULL, Value LONGCHAR NOT NULL LOCALIZABLE PRIMARY KEY Property)"
    "Directory (Directory CHAR(72) NOT NULL, Directory_Parent CHAR(72), DefaultDir CHAR(255) NOT NULL LOCALIZABLE PRIMARY KEY Directory)"
    "Component (Component CHAR(72) NOT NULL, ComponentId CHAR(38), Directory_ CHAR(72) NOT NULL, Attributes SHORT NOT NULL, Condition CHAR(255), KeyPath CHAR(72) PRIMARY KEY Component)"
    "Feature (Feature CHAR(38) NOT NULL, Feature_Parent CHAR(38), Title CHAR(64) LOCALIZABLE, Description CHAR(255) LOCALIZABLE, Display SHORT, Level SHORT NOT NULL, Directory_ CHAR(72), Attributes SHORT NOT NULL PRIMARY KEY Feature)"
    "FeatureComponents (Feature_ CHAR(38) NOT NULL, Component_ CHAR(72) NOT NULL PRIMARY KEY Feature_, Component_)"
    "File (File CHAR(72) NOT NULL, Component_ CHAR(72) NOT NULL, FileName CHAR(255) NOT NULL LOCALIZABLE, FileSize LONG NOT NULL, Version CHAR(72), Language CHAR(20), Attributes SHORT, Sequence LONG NOT NULL PRIMARY KEY File)"
    "Media (DiskId SHORT NOT NULL, LastSequence LONG NOT NULL, DiskPrompt CHAR(64) LOCALIZABLE, Cabinet CHAR(255), VolumeLabel CHAR(32), Source CHAR(72) PRIMARY KEY DiskId)"
    "Registry (Registry CHAR(72) NOT NULL, Root SHORT NOT NULL, Key CHAR(255) NOT NULL LOCALIZABLE, Name CHAR(255) LOCALIZABLE, Value LONGCHAR LOCALIZABLE, Component_ CHAR(72) NOT NULL PRIMARY KEY Registry)"
    "RemoveFile (FileKey CHAR(72) NOT NULL, Component_ CHAR(72) NOT NULL, FileName CHAR(255) LOCALIZABLE, DirProperty CHAR(72) NOT NULL, InstallMode SHORT NOT NULL PRIMARY KEY FileKey)"
    "Icon (Name CHAR(72) NOT NULL, Data OBJECT NOT NULL PRIMARY KEY Name)"
    "Shortcut (Shortcut CHAR(72) NOT NULL, Directory_ CHAR(72) NOT NULL, Name CHAR(128) NOT NULL LOCALIZABLE, Component_ CHAR(72) NOT NULL, Target CHAR(72) NOT NULL, Arguments CHAR(255), Description CHAR(255) LOCALIZABLE, Hotkey SHORT, Icon_ CHAR(72), IconIndex SHORT, ShowCmd SHORT, WkDir CHAR(72) PRIMARY KEY Shortcut)"
    "Upgrade (UpgradeCode CHAR(38) NOT NULL, VersionMin CHAR(20), VersionMax CHAR(20), Language CHAR(255), Attributes LONG NOT NULL, Remove CHAR(255), ActionProperty CHAR(72) NOT NULL PRIMARY KEY UpgradeCode, VersionMin, VersionMax, Language, Attributes)"
    "LaunchCondition (Condition CHAR(255) NOT NULL, Description CHAR(255) NOT NULL LOCALIZABLE PRIMARY KEY Condition)"
    "CustomAction (Action CHAR(72) NOT NULL, Type SHORT NOT NULL, Source CHAR(72), Target CHAR(255) PRIMARY KEY Action)"
)
$sequences = "InstallExecuteSequence", "InstallUISequence", "AdminExecuteSequence", "AdminUISequence"
foreach ($name in $sequences) { $tables += "$name (Action CHAR(72) NOT NULL, Condition CHAR(255), Sequence SHORT PRIMARY KEY Action)" }
function Add-Table([string]$table) {
    # Some of these names are words of the query language, so every name gets its marks.
    $marked = [regex]::Replace($table, '(?<=^|\(|, |KEY )([A-Z][A-Za-z_]*)(?= \(| [A-Z]+[ (,)]|,|\)$)', '`$1`')
    Invoke-Sql "CREATE TABLE $marked"
}
foreach ($table in $tables) { Add-Table $table }

$properties = [ordered]@{
    ProductCode = "{" + [guid]::NewGuid().ToString().ToUpper() + "}"; ProductLanguage = "1033"; ProductName = "AnviLLM"
    ProductVersion = $version; Manufacturer = $maker; UpgradeCode = $upgradeCode; ARPPRODUCTICON = "anvillm.ico"
    ARPNOMODIFY = "1"; ARPNOREPAIR = "1"; ARPURLINFOABOUT = "https://github.com/r00tw00t/AnviLLM"
    # For one user, and every file is written anew, also when its version is the same.
    MSIINSTALLPERUSER = "1"; REINSTALLMODE = "amus"; SecureCustomProperties = "DESKTOPICON;INSTALLFOLDER;NEWERVERSION;OLDVERSION"
}
foreach ($name in $properties.Keys) { Add-Row Property Property, Value $name, $properties[$name] }
$place = "Directory", "Directory_Parent", "DefaultDir"
Add-Row Directory $place "TARGETDIR", $null, "SourceDir"
Add-Row Directory $place "LocalAppDataFolder", "TARGETDIR", "."
Add-Row Directory $place "PROGRAMS", "LocalAppDataFolder", "Programs"
Add-Row Directory $place "INSTALLFOLDER", "PROGRAMS", "AnviLLM"
Add-Row Directory $place "ProgramMenuFolder", "TARGETDIR", "."
# 4: the registry says whether it is there, as Windows wants it for one user. 256: 64 bit.
Add-Row Component "Component", "ComponentId", "Directory_", "Attributes", "KeyPath" "AnviLLM", $component, "INSTALLFOLDER", 260, "Installed"
Add-Row Registry "Registry", "Root", "Key", "Name", "Value", "Component_" "Installed", 1, "Software\AnviLLM", "Installed", $version, "AnviLLM"
Add-Row Feature "Feature", "Title", "Display", "Level", "Attributes" "AnviLLM", "AnviLLM", 1, 1, 0
Add-Row FeatureComponents "Feature_", "Component_" "AnviLLM", "AnviLLM"
for ($i = 0; $i -lt $files.Count; $i++) {
    $file = $files[$i]
    $number = $file.VersionInfo
    $fileVersion = if ($number.FileVersion) { "$($number.FileMajorPart).$($number.FileMinorPart).$($number.FileBuildPart).$($number.FilePrivatePart)" }
    $language = if ($fileVersion) { "0" }
    $short = "F{0:D7}{1}" -f ($i + 1), $file.Extension.Substring(0, [Math]::Min(4, $file.Extension.Length))
    Add-Row File "File", "Component_", "FileName", "FileSize", "Version", "Language", "Attributes", "Sequence" `
        "F$($i + 1)", "AnviLLM", "$short|$($file.Name)", ([int]$file.Length), $fileVersion, $language, 512, ($i + 1)
}
Add-Row Media "DiskId", "LastSequence", "Cabinet" 1, $files.Count, "#files.cab"
Add-Stream _Streams "files.cab" "$work\files.cab"
Add-Stream Icon "anvillm.ico" (Join-Path $PSScriptRoot "assets\logo\anvillm.ico")
Add-Row Shortcut "Shortcut", "Directory_", "Name", "Component_", "Target", "WkDir" "Start", "ProgramMenuFolder", "AnviLLM", "AnviLLM", "[INSTALLFOLDER]anvillm-gui.exe", "INSTALLFOLDER"
# The folder goes when it is empty. The user's settings beside the program stay.
Add-Row RemoveFile "FileKey", "Component_", "DirProperty", "InstallMode" "Folder", "AnviLLM", "INSTALLFOLDER", 2
# 512: also the same version, so that a new installer for the same program replaces it too.
Add-Row Upgrade "UpgradeCode", "VersionMax", "Attributes", "ActionProperty" $upgradeCode, $version, 512, "OLDVERSION"
Add-Row Upgrade "UpgradeCode", "VersionMin", "Attributes", "ActionProperty" $upgradeCode, $version, 2, "NEWERVERSION"
Add-Row LaunchCondition "Condition", "Description" "Installed OR NOT NEWERVERSION", "A newer version of AnviLLM is already installed."

$start = [ordered]@{ CostInitialize = 800; FileCost = 900; CostFinalize = 1000 }
$copy = [ordered]@{ InstallValidate = 1400; InstallInitialize = 1500; InstallFiles = 4000; InstallFinalize = 6600 }
$find = [ordered]@{ FindRelatedProducts = 25; LaunchConditions = 100; ValidateProductID = 700 }
$install = [ordered]@{ MigrateFeatureStates = 1200; RemoveExistingProducts = 1501; ProcessComponents = 1600; UnpublishFeatures = 1800
    RemoveRegistryValues = 2600; RemoveShortcuts = 3200; RemoveFiles = 3500; CreateShortcuts = 4500; WriteRegistryValues = 5000
    RegisterUser = 6000; RegisterProduct = 6100; PublishFeatures = 6300; PublishProduct = 6400 }
$orders = @{ InstallExecuteSequence = $find, $start, $install, $copy; InstallUISequence = $find, $start, @{ ExecuteAction = 1300 }
    AdminExecuteSequence = $start, $copy, @{ InstallAdminPackage = 3900 }; AdminUISequence = $start, @{ ExecuteAction = 1300 } }
foreach ($name in $sequences) {
    foreach ($part in $orders[$name]) { foreach ($action in $part.Keys) { Add-Row $name "Action", "Sequence" $action, ([int]$part[$action]) } }
}

foreach ($part in "folder", "parts", "desktop", "pages", "uninstall") { . (Join-Path $PSScriptRoot "installer\$part.ps1") }

# What Windows shows in the details of the file. 15 = 2 (packed files) + 8 (no administrator rights).
$summary = Use-Member $database "SummaryInformation" "GetProperty" @(20)
$about = [ordered]@{ 2 = "Installation Database"; 3 = "AnviLLM $version"; 4 = $maker; 5 = "Installer"; 7 = "x64;1033"
    9 = "{" + [guid]::NewGuid().ToString().ToUpper() + "}"; 14 = 500; 15 = 10; 18 = "AnviLLM make-installer.ps1"; 19 = 2 }
foreach ($number in $about.Keys) { Use-Member $summary "Property" "SetProperty" @([int]$number, $about[[object]$number]) | Out-Null }
Use-Member $summary "Persist" "InvokeMethod" $null | Out-Null
Use-Member $database "Commit" "InvokeMethod" $null | Out-Null
foreach ($thing in $summary, $database, $windows) { [Runtime.InteropServices.Marshal]::FinalReleaseComObject($thing) | Out-Null }
[GC]::Collect(); [GC]::WaitForPendingFinalizers()
Remove-Item $work -Recurse
Get-Item $Installer | Select-Object Name, Length
