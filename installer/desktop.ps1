# The icon on the desktop. A box on the first page asks for it, and DESKTOPICON=0 on the command line leaves it out.
# make-installer.ps1 runs this file after folder.ps1 and parts.ps1.

# The icon is a component of its own, so that it can be left out. This number must never change.
Add-Row Directory "Directory", "Directory_Parent", "DefaultDir" "DesktopFolder", "TARGETDIR", "."
Add-Row Component "Component", "ComponentId", "Directory_", "Attributes", "Condition", "KeyPath" `
    "DesktopIcon", "{C4D2A9B6-5E18-4F73-A0C9-3B7F6E1D8254}", "DesktopFolder", 260, "DESKTOPICON = 1", "DesktopIcon"
Add-Row Registry "Registry", "Root", "Key", "Name", "Value", "Component_" "DesktopIcon", 1, "Software\AnviLLM", "DesktopIcon", "1", "DesktopIcon"
Add-Row FeatureComponents "Feature_", "Component_" "AnviLLM", "DesktopIcon"
Add-Row Shortcut "Shortcut", "Directory_", "Name", "Component_", "Target", "WkDir" "Desktop", "DesktopFolder", "AnviLLM", "DesktopIcon", "[INSTALLFOLDER]anvillm-gui.exe", "INSTALLFOLDER"

# The answer is saved with every install, "answer" for no and "answer1" for yes, and an update starts from it.
Add-Row Registry "Registry", "Root", "Key", "Name", "Value", "Component_" "DesktopAnswer", 1, "Software\AnviLLM", "DesktopAnswer", "answer[DESKTOPICON]", "AnviLLM"
Add-Row RegLocator "Signature_", "Root", "Key", "Name", "Type" "DesktopAnswer", 1, "Software\AnviLLM", "DesktopAnswer", 2
Add-Row AppSearch "Property", "Signature_" "DESKTOPANSWER", "DesktopAnswer"
# 51 sets a property. 256: only once, so that a box without its tick isn't ticked again after the pages.
Add-Row CustomAction "Action", "Type", "Source", "Target" "WantDesktopIcon", 307, "DESKTOPICON", "1"
foreach ($name in "InstallUISequence", "InstallExecuteSequence") {
    Add-Row $name "Action", "Condition", "Sequence" "WantDesktopIcon", 'NOT DESKTOPICON AND (NOT DESKTOPANSWER OR DESKTOPANSWER = "answer1")', 780
}

Add-Row CheckBox "Property", "Value" "DESKTOPICON", "1"
function Add-DesktopBox([string]$page, [int]$y) {
    Add-Control $page "Desktop" "CheckBox" @(20, $y, 330, 17) @{ Property = "DESKTOPICON"; Text = "Put an icon on the &desktop" }
}
