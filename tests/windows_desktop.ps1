# Run in Windows PowerShell with a fresh CI profile. Scope UI Automation to this app.
param([Parameter(Mandatory = $true)][string]$Binary)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes

function Wait-ExplorerElement([string]$Name) {
    $condition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ($app.HasExited) { throw 'Application exited during the desktop test.' }
        $element = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $condition)
        if ($element) { return $element }
        Start-Sleep -Milliseconds 250
    } while ($timer.Elapsed.TotalSeconds -lt 30)
    throw "Missing desktop element: $Name"
}

$app = Start-Process -FilePath (Resolve-Path $Binary).Path -PassThru
try {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        $app.Refresh()
        if ($app.HasExited) { throw 'Application exited during startup.' }
    } while ($app.MainWindowHandle -eq 0 -and $timer.Elapsed.TotalSeconds -lt 30)
    if ($app.MainWindowHandle -eq 0 -or -not $app.Responding) {
        throw 'No responsive application window.'
    }
    $window = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
    $sample = Wait-ExplorerElement 'Explore a synthetic sample'
    $sample.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $null = Wait-ExplorerElement 'Log events'
    $search = Wait-ExplorerElement 'Search logs'
    $search.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue('POST /LOGIN')
    # Keep the source ASCII for Windows PowerShell 5.1.
    $expected = "1{0}2 of 2 events" -f [char]0x2013
    $text = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::Text)
    # WebView2 can expose the footer as several adjacent text nodes.
    $timer.Restart()
    do {
        Start-Sleep -Milliseconds 250
        $nodes = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, $text)
        $labels = ($nodes | ForEach-Object { $_.Current.Name }) -join ''
        if ($labels.Contains($expected)) { break }
    } while ($timer.Elapsed.TotalSeconds -lt 30)
    if (-not $labels.Contains($expected)) { throw 'Expected two matching sample events.' }
    Write-Host 'Passed: Windows desktop launch, sample import and two case-insensitive matches.'
}
finally {
    if (-not $app.HasExited) {
        if (-not $app.CloseMainWindow() -or -not $app.WaitForExit(15000)) {
            throw 'The test window did not close normally.'
        }
    }
    $app.Dispose()
}
