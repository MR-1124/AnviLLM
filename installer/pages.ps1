# The pages of the installer. make-installer.ps1 runs this file after folder.ps1, parts.ps1 and desktop.ps1.
#   first page (Start, Update or Repair) -> Progress -> Done or Failed

$locked = "INSTALLFOLDER ~<< ProgramFiles64Folder OR INSTALLFOLDER ~<< ProgramFilesFolder OR INSTALLFOLDER ~<< WindowsFolder"
$lockedNote = "Windows only lets administrators change this folder.`r`nAnviLLM keeps its settings beside the program, so it needs a folder of your own."
$fullNote = "There isn't enough free space on this drive. Please choose a folder on another drive, or make some space first."
$stay = "EndDialog", "Return"
# A path that is typed in may lack its last mark. With it, C:\Windows is found to be a locked folder too.
$endMark = "[INSTALLFOLDER]", "[INSTALLFOLDER]\", 'NOT (INSTALLFOLDER >> "\")'

# --- The first page, one of three. ---
$order = "Install", "Folder", "Change", "Desktop", "Cancel"
Add-Page Start "Install AnviLLM" @("Cancel=Cancel", "Install=&Install") $order "Install" "Cancel"
Add-Text Start "About" @(20, 62, 330, 14) "AnviLLM will be installed in this folder:"
Add-Control Start "Folder" "PathEdit" @(20, 80, 252, 16) @{ Property = "INSTALLFOLDER" }
Add-Control Start "Change" "PushButton" @(278, 79, 72, 18) @{ Text = "&Change..." }
Add-DesktopBox Start 104
Add-Text Start "Hint" @(20, 130, 330, 50) "If you don't know what to choose, leave it as it is and click Install.`r`n`r`nThe AI model isn't included. AnviLLM can find one that suits your PC and download it afterwards."
# The suggested folder doesn't exist yet, and its list would be empty. So the choice starts at the top of the drive.
Add-Events Start "Change" @(@("[FOLDERBEFORE]", "[INSTALLFOLDER]"), @("[INSTALLFOLDER]", "[WindowsVolume]"), @("SpawnDialog", "Browse"))
Add-Events Start "Install" @($endMark,
    @("[NOTE]", $lockedNote, $locked), @("SpawnDialog", "Note", $locked),
    @("SetTargetPath", "INSTALLFOLDER", "NOT ($locked)"),
    @("[NOTE]", $fullNote, "NOT ($locked) AND OutOfDiskSpace = 1"),
    @("SpawnDialog", "Note", "NOT ($locked) AND OutOfDiskSpace = 1"),
    ($stay + "NOT ($locked) AND OutOfDiskSpace <> 1"))
Add-Events Start "Cancel" @(, @("EndDialog", "Exit"))
Set-TabOrder Start $order

# An update stays in its folder, because the settings lie there beside the program.
$order = "Install", "Desktop", "Cancel"
Add-Page Update "Update AnviLLM" @("Cancel=Cancel", "Install=&Update") $order "Install" "Cancel"
Add-Text Update "About" @(20, 62, 330, 14) "AnviLLM will be updated to version [ProductVersion] in this folder:"
Add-Text Update "Folder" @(20, 80, 330, 28) "[INSTALLFOLDER]"
Add-DesktopBox Update 110
Add-Text Update "Hint" @(20, 136, 330, 40) "Your chats and settings stay as they are."
Add-Events Update "Install" @(
    @("[NOTE]", $fullNote, "OutOfDiskSpace = 1"), @("SpawnDialog", "Note", "OutOfDiskSpace = 1"), ($stay + "OutOfDiskSpace <> 1"))
Add-Events Update "Cancel" @(, @("EndDialog", "Exit"))
Set-TabOrder Update $order

$order = "Close", "Repair", "Uninstall"
Add-Page Repair "AnviLLM is already installed" @("Close=Close", "Uninstall=&Uninstall...", "Repair=&Repair") $order "Close" "Close"
Add-Text Repair "About" @(20, 62, 330, 44) "You'll find AnviLLM in the Start menu. It is in this folder:`r`n[INSTALLFOLDER]"
Add-Text Repair "Hint" @(20, 112, 330, 60) "If it doesn't start, click Repair to put its files back. Your chats and settings stay.`r`n`r`nUninstall first asks what should be deleted."
Add-Events Repair "Repair" @(@("Reinstall", "ALL"), $stay)
Add-Events Repair "Uninstall" @(@("DoAction", "AskWhatGoes"), @("EndDialog", "Exit"))
Add-Events Repair "Close" @(, @("EndDialog", "Exit"))
Set-TabOrder Repair $order

# --- Choosing a folder. ---
$order = "Folders", "Path", "OK", "Cancel", "Drive", "Up", "New"
Add-Page Browse "Choose a folder" @("Cancel=Cancel", "OK=OK") $order "OK" "Cancel"
# 0x70000: drives that stay in the computer, drives that can be taken out, and drives in the network.
Add-Control Browse "Drive" "DirectoryCombo" @(20, 56, 206, 80) @{ Attributes = 0x70003; Property = "INSTALLFOLDER" }
Add-Control Browse "Up" "PushButton" @(232, 55, 50, 17) @{ Text = "&Up" }
Add-Control Browse "New" "PushButton" @(286, 55, 64, 17) @{ Text = "&New folder" }
Add-Control Browse "Folders" "DirectoryList" @(20, 76, 330, 78) @{ Attributes = $sunken; Property = "INSTALLFOLDER" }
Add-Control Browse "Path" "PathEdit" @(20, 160, 330, 16) @{ Property = "INSTALLFOLDER" }
Add-Events Browse "Up" @(, @("DirectoryListUp", "0"))
Add-Events Browse "New" @(, @("DirectoryListNew", "0"))
# The files never lie loose among other things: the chosen folder gets a folder AnviLLM.
# SetTargetPath comes after that, because it refuses a folder without the right to write, such as the top of drive C.
Add-Events Browse "OK" @($endMark,
    @("[NOTE]", $lockedNote, $locked), @("SpawnDialog", "Note", $locked),
    @("[INSTALLFOLDER]", "[INSTALLFOLDER]AnviLLM\", "NOT ($locked) AND NOT (INSTALLFOLDER ~>> `"\AnviLLM\`")"),
    @("SetTargetPath", "INSTALLFOLDER", "NOT ($locked)"),
    ($stay + "NOT ($locked)"))
Add-Events Browse "Cancel" @(@("[INSTALLFOLDER]", "[FOLDERBEFORE]"), $stay)
Set-TabOrder Browse $order

# --- While it works. ---
# Attributes 1: the installer goes on while this page is open.
Add-Page Progress "Installing AnviLLM" @(, "Cancel=Cancel") @(, "Cancel") "Cancel" "Cancel" 1
Add-Text Progress "About" @(20, 62, 330, 28) "This takes a moment. The installer tells you when it is done."
Add-Control Progress "Bar" "ProgressBar" @(20, 98, 330, 12) @{ Attributes = 0x10001 }
Add-Row EventMapping "Dialog_", "Control_", "Event", "Attribute" "Progress", "Bar", "SetProgress", "Progress"
Add-Events Progress "Cancel" @(, @("SpawnDialog", "Stop"))
Set-TabOrder Progress @(, "Cancel")

$order = "No", "Yes"
Add-Page Stop "Stop installing?" @("No=&Go on", "Yes=&Stop") $order "No" "No"
Add-Text Stop "About" @(20, 62, 330, 40) "AnviLLM isn't installed yet. If you stop now, your PC stays as it was."
Add-Events Stop "Yes" @(, @("EndDialog", "Exit"))
Add-Events Stop "No" @(, $stay)
Set-TabOrder Stop $order

# --- The end. ---
$order = "Close", "Open", "Guide"
Add-Page Done "AnviLLM is installed" @(, "Close=&Finish") $order "Close" "Close"
Add-Text Done "About" @(20, 62, 330, 44) "You'll find AnviLLM in the Start menu. It is in this folder:`r`n[INSTALLFOLDER]"
Add-Control Done "Guide" "Hyperlink" @(20, 108, 330, 40) @{ Text = 'AnviLLM needs a model before it can answer. Auto tune, at the lower left of its window, finds one for your PC and downloads it. If you would rather choose one yourself, see <a href="https://github.com/r00tw00t/AnviLLM#quick-start">the Quick start</a>.' }
Add-Control Done "Open" "CheckBox" @(20, 152, 330, 17) @{ Property = "OPENANVILLM"; Text = "&Open AnviLLM now" }
Add-Row CheckBox "Property", "Value" "OPENANVILLM", "1"
Add-Row Property "Property", "Value" "OPENANVILLM", "1"
# 34 starts a program in a folder. 192: without waiting for its end.
Add-Row CustomAction "Action", "Type", "Source", "Target" "OpenAnviLLM", 226, "INSTALLFOLDER", '"[INSTALLFOLDER]anvillm-gui.exe"'
Add-Events Done "Close" @(@("DoAction", "OpenAnviLLM", "OPENANVILLM"), $stay)
Set-TabOrder Done $order

Add-Page Failed "Something went wrong" @(, "Close=Close") @(, "Close") "Close" "Close"
Add-Text Failed "About" @(20, 62, 330, 80) "The installer had to stop, and the program is as it was before.`r`n`r`nTry it once more. If it stops again while installing, choose another folder."
Add-Events Failed "Close" @(, @("EndDialog", "Exit"))
Set-TabOrder Failed @(, "Close")

# --- Pages that open on top of another one. ---
Add-Page Note "Please choose another folder" @(, "OK=OK") @(, "OK") "OK" "OK"
Add-Text Note "About" @(20, 62, 330, 80) "[NOTE]"
Add-Events Note "OK" @(, $stay)
Set-TabOrder Note @(, "OK")

# Windows opens this one by its name when AnviLLM is running, and fills the list.
$order = "Retry", "Exit", "List"
Add-Page FilesInUse "Please close AnviLLM" @("Exit=Cancel", "Retry=&Try again") $order "Retry" "Exit"
Add-Text FilesInUse "About" @(20, 62, 330, 28) "These programs are still open. Close them, then click Try again."
Add-Control FilesInUse "List" "ListBox" @(20, 94, 330, 76) @{ Attributes = $sunken; Property = "FileInUseProcess" }
Add-Events FilesInUse "Retry" @(, @("EndDialog", "Retry"))
Add-Events FilesInUse "Exit" @(, @("EndDialog", "Exit"))
Set-TabOrder FilesInUse $order

# Windows shows its error messages here, with the buttons that fit. The names of the buttons are fixed.
$buttons = [ordered]@{ N = "No", "ErrorNo"; Y = "Yes", "ErrorYes"; A = "Stop", "ErrorAbort"; C = "Cancel", "ErrorCancel"
    I = "Ignore", "ErrorIgnore"; O = "OK", "ErrorOk"; R = "Try again", "ErrorRetry" }
Add-Row Property "Property", "Value" "ErrorDialog", "Problem"
# 0x10000 marks the page for errors.
Add-Page Problem "There is a problem" @() @(, "ErrorText") $null $null 0x10003
Add-Text Problem "ErrorText" @(20, 62, 330, 110) "The installer can't go on."
foreach ($name in $buttons.Keys) {
    Add-Control Problem $name "PushButton" @(288, 194, 70, 17) @{ Text = $buttons[$name][0] }
    Add-Events Problem $name @(, @("EndDialog", $buttons[$name][1]))
}

# --- When each page comes. -1 is the end, -3 is a failure. ---
$page = "Action", "Condition", "Sequence"
Add-Row InstallUISequence $page "Start", "NOT Installed AND NOT OLDVERSION", 1230
Add-Row InstallUISequence $page "Update", "NOT Installed AND OLDVERSION", 1231
Add-Row InstallUISequence $page "Repair", "Installed AND NOT UNINSTALLER AND NOT REMOVE AND NOT REINSTALL", 1232
Add-Row InstallUISequence $page "Progress", "NOT UNINSTALLER", 1280
Add-Row InstallUISequence $page "Done", 'NOT UNINSTALLER AND NOT REMOVE', -1
Add-Row InstallUISequence $page "Failed", $null, -3
