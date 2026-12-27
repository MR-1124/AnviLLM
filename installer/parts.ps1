# What the pages of the installer are put together from. make-installer.ps1 runs this file before pages.ps1.
# Sizes are in the units of Windows Installer: a twelfth of the height of the normal letters.

Add-Table "Dialog (Dialog CHAR(72) NOT NULL, HCentering SHORT NOT NULL, VCentering SHORT NOT NULL, Width SHORT NOT NULL, Height SHORT NOT NULL, Attributes LONG, Title CHAR(128) LOCALIZABLE, Control_First CHAR(50) NOT NULL, Control_Default CHAR(50), Control_Cancel CHAR(50) PRIMARY KEY Dialog)"
Add-Table "Control (Dialog_ CHAR(72) NOT NULL, Control CHAR(50) NOT NULL, Type CHAR(20) NOT NULL, X SHORT NOT NULL, Y SHORT NOT NULL, Width SHORT NOT NULL, Height SHORT NOT NULL, Attributes LONG, Property CHAR(72), Text LONGCHAR LOCALIZABLE, Control_Next CHAR(50), Help CHAR(50) LOCALIZABLE PRIMARY KEY Dialog_, Control)"
Add-Table "ControlCondition (Dialog_ CHAR(72) NOT NULL, Control_ CHAR(50) NOT NULL, Action CHAR(50) NOT NULL, Condition CHAR(255) NOT NULL PRIMARY KEY Dialog_, Control_, Action, Condition)"
Add-Table "ControlEvent (Dialog_ CHAR(72) NOT NULL, Control_ CHAR(50) NOT NULL, Event CHAR(50) NOT NULL, Argument CHAR(255) NOT NULL, Condition CHAR(255), Ordering SHORT PRIMARY KEY Dialog_, Control_, Event, Argument, Condition)"
Add-Table "EventMapping (Dialog_ CHAR(72) NOT NULL, Control_ CHAR(50) NOT NULL, Event CHAR(50) NOT NULL, Attribute CHAR(50) NOT NULL PRIMARY KEY Dialog_, Control_, Event)"
Add-Table "TextStyle (TextStyle CHAR(72) NOT NULL, FaceName CHAR(32) NOT NULL, Size SHORT NOT NULL, Color LONG, StyleBits SHORT PRIMARY KEY TextStyle)"
Add-Table "UIText (Key CHAR(72) NOT NULL, Text CHAR(255) LOCALIZABLE PRIMARY KEY Key)"
Add-Table "CheckBox (Property CHAR(72) NOT NULL, Value CHAR(64) PRIMARY KEY Property)"
Add-Table "ListBox (Property CHAR(72) NOT NULL, Order SHORT NOT NULL, Value CHAR(64) NOT NULL, Text CHAR(64) LOCALIZABLE PRIMARY KEY Property, Order)"
Add-Table "Binary (Name CHAR(72) NOT NULL, Data OBJECT NOT NULL PRIMARY KEY Name)"

Add-Stream Binary "Logo" (Join-Path $PSScriptRoot "..\assets\logo\anvillm.ico")
Add-Row TextStyle "TextStyle", "FaceName", "Size" "Normal", "Segoe UI", 9
Add-Row TextStyle "TextStyle", "FaceName", "Size" "Heading", "Segoe UI", 15
Add-Row Property "Property", "Value" "DefaultUIFont", "Normal"
Add-Row UIText "Key", "Text" "NewFolder", "New|New folder"

$pageWidth = 370
$pageHeight = 220
$visible = 1; $enabled = 3; $sunken = 7
$plainText = 0x20003    # an & stays an &

# One thing on a page. $more can hold Property, Text and Attributes.
function Add-Control([string]$page, [string]$name, [string]$type, [int[]]$box, $more = @{}) {
    $attributes = if ($null -ne $more.Attributes) { $more.Attributes } else { $enabled }
    Add-Row Control "Dialog_", "Control", "Type", "X", "Y", "Width", "Height", "Attributes", "Property", "Text" `
        $page, $name, $type, $box[0], $box[1], $box[2], $box[3], ([int]$attributes), $more.Property, $more.Text
}
function Add-Text([string]$page, [string]$name, [int[]]$box, [string]$text) {
    Add-Control $page $name "Text" $box @{ Attributes = $plainText; Text = $text }
}
# What a button does, in this order: event, argument, and optionally when.
function Add-Events([string]$page, [string]$button, [object[]]$events) {
    for ($i = 0; $i -lt $events.Count; $i++) {
        $when = if ($events[$i].Count -gt 2) { $events[$i][2] } else { "1" }
        Add-Row ControlEvent "Dialog_", "Control_", "Event", "Argument", "Condition", "Ordering" `
            $page, $button, $events[$i][0], $events[$i][1], $when, ($i + 1)
    }
}
# The buttons at the bottom, from the right to the left. The tab key goes through $order and starts at its first.
function Add-Page([string]$page, [string]$heading, [string[]]$buttons, [string[]]$order, [string]$default, [string]$cancel,
    [int]$attributes = 3) {
    Add-Row Dialog "Dialog", "HCentering", "VCentering", "Width", "Height", "Attributes", "Title", "Control_First", "Control_Default", "Control_Cancel" `
        $page, 50, 50, $pageWidth, $pageHeight, $attributes, "AnviLLM [ProductVersion]", $order[0], $default, $cancel
    # 0x600000: the 48 pixel picture of the icon. 0x100000: in its own size.
    Add-Control $page "Logo" "Icon" @(18, 14, 36, 36) @{ Attributes = 0x700001; Text = "Logo" }
    Add-Text $page "Heading" @(66, 20, 290, 24) "{\Heading}$heading"
    Add-Control $page "Line" "Line" @(0, 184, $pageWidth, 0) @{ Attributes = $visible }
    for ($i = 0; $i -lt $buttons.Count; $i++) {
        $name, $text = $buttons[$i] -split "=", 2
        Add-Control $page $name "PushButton" @(($pageWidth - 82 - 76 * $i), 194, 70, 17) @{ Text = $text }
    }
}
# Called when everything is on the page.
function Set-TabOrder([string]$page, [string[]]$order) {
    for ($i = 0; $i -lt $order.Count; $i++) {
        $next = $order[($i + 1) % $order.Count]
        Invoke-Sql "UPDATE ``Control`` SET ``Control_Next``='$next' WHERE ``Dialog_``='$page' AND ``Control``='$($order[$i])'"
    }
}
