# The folder AnviLLM goes into: the one that is chosen on the first page, or INSTALLFOLDER=... on the command line.
# It is written down for this user, because an update and an uninstall have to find it again.
# make-installer.ps1 runs this file. It uses Add-Table and Add-Row from there.

Add-Table "AppSearch (Property CHAR(72) NOT NULL, Signature_ CHAR(72) NOT NULL PRIMARY KEY Property, Signature_)"
Add-Table "Signature (Signature CHAR(72) NOT NULL, FileName CHAR(255) NOT NULL, MinVersion CHAR(20), MaxVersion CHAR(20), MinSize LONG, MaxSize LONG, MinDate LONG, MaxDate LONG, Languages CHAR(255) PRIMARY KEY Signature)"
Add-Table "RegLocator (Signature_ CHAR(72) NOT NULL, Root SHORT NOT NULL, Key CHAR(255) NOT NULL, Name CHAR(255), Type SHORT PRIMARY KEY Signature_)"

# Root 1 is the user's own part of the registry. Type 2 takes the value as it stands there.
Add-Row Registry "Registry", "Root", "Key", "Name", "Value", "Component_" "Folder", 1, "Software\AnviLLM", "Folder", "[INSTALLFOLDER]", "AnviLLM"
Add-Row RegLocator "Signature_", "Root", "Key", "Name", "Type" "SavedFolder", 1, "Software\AnviLLM", "Folder", 2
Add-Row AppSearch "Property", "Signature_" "SAVEDFOLDER", "SavedFolder"

# 51 sets a property. A folder from the command line or from the first page goes before the saved one.
Add-Row CustomAction "Action", "Type", "Source", "Target" "UseSavedFolder", 51, "INSTALLFOLDER", "[SAVEDFOLDER]"
Add-Row CustomAction "Action", "Type", "Source", "Target" "ShowFolderInSettings", 51, "ARPINSTALLLOCATION", "[INSTALLFOLDER]"
foreach ($name in "InstallUISequence", "InstallExecuteSequence") {
    Add-Row $name "Action", "Sequence" "AppSearch", 50
    Add-Row $name "Action", "Condition", "Sequence" "UseSavedFolder", "SAVEDFOLDER AND NOT INSTALLFOLDER", 790
}
Add-Row InstallExecuteSequence "Action", "Sequence" "ShowFolderInSettings", 1010
