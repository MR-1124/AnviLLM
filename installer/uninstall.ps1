# "Uninstall AnviLLM" in the Start menu, and the page that asks what else should go: chats, settings and models.
# make-installer.ps1 runs this file after pages.ps1.
#
# The Start menu and the button on the page Repair start AnviLLM with --uninstall (src/uninstalling/). It looks at what
# there is and opens this installer again with REMOVE=ALL, UNINSTALLER=1 and a text for each box. What gets a tick is deleted by
# AnviLLM as well, before it is removed itself. That belongs to the pages. Without them, as in an update, in the
# settings of Windows or with /qn, nothing but the program is ever deleted.

Add-Row Shortcut "Shortcut", "Directory_", "Name", "Component_", "Target", "Arguments", "WkDir" `
    "Uninstall", "ProgramMenuFolder", "UNINST~1|Uninstall AnviLLM", "AnviLLM", "[INSTALLFOLDER]anvillm-gui.exe", "--uninstall [ProductCode]", "INSTALLFOLDER"
# 34 starts a program in a folder. 192: without waiting for its end. 64: the rest goes on whatever it says.
Add-Row CustomAction "Action", "Type", "Source", "Target" "AskWhatGoes", 226, "INSTALLFOLDER", '"[INSTALLFOLDER]anvillm-gui.exe" --uninstall [ProductCode]'
Add-Row CustomAction "Action", "Type", "Source", "Target" "DeleteTicked", 98, "INSTALLFOLDER", `
    '"[INSTALLFOLDER]anvillm-gui.exe" --delete-saved [DELETECHATS] [DELETESETTINGS] [DELETEMODELS]'

# --- The page that asks. No box has a tick at first, and what isn't there has no box. ---
$order = "Cancel", "Chats", "Settings", "Models", "Uninstall"
Add-Page Remove "Uninstall AnviLLM" @("Cancel=Cancel", "Uninstall=&Uninstall") $order "Cancel" "Cancel"
Add-Text Remove "About" @(20, 56, 330, 12) "Select what else to delete. Everything else stays on your PC."
$boxes = @(
    @("Chats", "&Chats and their pictures", "CHATSFOUND", "DELETECHATS", "chats"),
    @("Settings", "&Settings and saved API keys", "SETTINGSFOUND", "DELETESETTINGS", "settings"),
    @("Models", "&Models that Auto tune downloaded", "MODELSFOUND", "DELETEMODELS", "models"))
for ($i = 0; $i -lt $boxes.Count; $i++) {
    $name, $text, $found, $property, $word = $boxes[$i]
    $y = 74 + 30 * $i
    Add-Control Remove $name "CheckBox" @(20, $y, 330, 14) @{ Property = $property; Text = $text }
    Add-Text Remove "${name}Found" @(33, ($y + 14), 322, 12) "[$found]"
    Add-Row CheckBox "Property", "Value" $property, $word
    Add-Row ControlCondition "Dialog_", "Control_", "Action", "Condition" "Remove", $name, "Hide", "NOT $found"
}
Add-Text Remove "Own" @(20, 166, 335, 12) "Files the model created for you, and models you added yourself, are always kept."
$ticked = "DELETECHATS OR DELETESETTINGS OR DELETEMODELS"
# The question takes the place of this page. An answer from a page on top of it can come too late for the next event.
Add-Events Remove "Uninstall" @(@("NewDialog", "Sure", $ticked), ($stay + "NOT ($ticked)"))
Add-Events Remove "Cancel" @(, @("EndDialog", "Exit"))
Set-TabOrder Remove $order

$order = "No", "Yes"
Add-Page Sure "Delete permanently?" @("No=&Go back", "Yes=&Delete") $order "No" "No"
Add-Text Sure "About" @(20, 62, 330, 60) "What you selected will be deleted permanently and won't go to the Recycle Bin.`r`n`r`nThen AnviLLM will be uninstalled."
Add-Events Sure "Yes" @(@("[SURE]", "1"), $stay)
Add-Events Sure "No" @(, @("NewDialog", "Remove"))
Set-TabOrder Sure $order

# --- While it works, and the end. There is no way back here, so there is no button. ---
Add-Page Removing "Uninstalling AnviLLM" @() @(, "About") $null $null 1
Add-Text Removing "About" @(20, 62, 330, 28) "This takes a moment."
Add-Control Removing "Bar" "ProgressBar" @(20, 98, 330, 12) @{ Attributes = 0x10001 }
Add-Row EventMapping "Dialog_", "Control_", "Event", "Attribute" "Removing", "Bar", "SetProgress", "Progress"

Add-Page Gone "AnviLLM is uninstalled" @(, "Close=&Finish") @(, "Close") "Close" "Close"
Add-Text Gone "About" @(20, 62, 330, 90) "AnviLLM has been uninstalled. What you didn't select is still on your PC, and AnviLLM will find it if you install it again."
Add-Events Gone "Close" @(, $stay)
Set-TabOrder Gone @(, "Close")

# 1300 is the work itself. The page after it only comes when that went well.
$page = "Action", "Condition", "Sequence"
Add-Row InstallUISequence $page "Remove", "Installed AND UNINSTALLER", 1233
Add-Row InstallUISequence $page "Removing", "Installed AND UNINSTALLER", 1281
Add-Row InstallUISequence $page "DeleteTicked", "Installed AND UNINSTALLER AND SURE AND ($ticked)", 1290
Add-Row InstallUISequence $page "Gone", "UNINSTALLER", 1310
