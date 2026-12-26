# Open the sample document, take a picture of the screen, and check that the
# reader is still running.
param([Parameter(Mandatory)][string]$App)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
New-Item -ItemType Directory -Force screenshots | Out-Null

function Save-Screen([string]$Name) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    $graphics.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $picture.Save((Join-Path (Resolve-Path screenshots) $Name))
    # A small copy in the log, to look at without a download.
    $small = New-Object System.Drawing.Bitmap $picture, 900, ([int](900 * $area.Height / $area.Width))
    $data = New-Object System.IO.MemoryStream
    $small.Save($data, [System.Drawing.Imaging.ImageFormat]::Jpeg)
    Write-Host "$Name data:image/jpeg;base64,$([Convert]::ToBase64String($data.ToArray()))"
}

$reader = Start-Process (Resolve-Path $App) -ArgumentList (Resolve-Path apps/apple) -PassThru
Start-Sleep -Seconds 12
Save-Screen 'light.png'
if ($reader.HasExited) {
    Get-Content (Join-Path ([System.IO.Path]::GetTempPath()) 'MdSuite-error.txt') -ErrorAction SilentlyContinue
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Level = 2 } -MaxEvents 5 |
        Format-List TimeCreated, ProviderName, Message
    throw "The reader closed with code $($reader.ExitCode)"
}
$reader.Refresh()
if ($reader.MainWindowTitle -notlike 'sample.md*') { throw "Unexpected title: $($reader.MainWindowTitle)" }

$window = [System.Windows.Automation.AutomationElement]::FromHandle($reader.MainWindowHandle)
$named = {
    param([string]$Name)
    $condition = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
}
if (-not (& $named 'Leitor do MdSuite')) { throw 'The document is not on screen' }
Stop-Process -Id $reader.Id
