# Run in Windows PowerShell with a fresh CI profile. Scope UI Automation to this app.
param([Parameter(Mandatory = $true)][string]$Binary)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class ExplorerTestWindow {
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr window);
}
'@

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

function Import-Log([string]$Path) {
    $button = Wait-ExplorerElement 'Import log file'
    $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $dialogCondition = [System.Windows.Automation.AndCondition]::new([System.Windows.Automation.Condition[]]@(
        [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::ProcessIdProperty, $app.Id)
        [System.Windows.Automation.PropertyCondition]::new(
            [System.Windows.Automation.AutomationElement]::ClassNameProperty, '#32770')
    ))
    $nameCondition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, '1148')
    $editCondition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::ControlTypeProperty,
        [System.Windows.Automation.ControlType]::Edit)
    $openCondition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty, '1')
    $root = [System.Windows.Automation.AutomationElement]::RootElement
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 250
        $dialog = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $dialogCondition)
        if ($dialog) {
            $filename = $dialog.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $nameCondition)
            $confirm = $dialog.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $openCondition)
        }
    } while ((-not $filename -or -not $confirm) -and $timer.Elapsed.TotalSeconds -lt 30)
    if (-not $filename -or -not $confirm) { throw 'Missing controls in the native file chooser.' }
    $resolvedPath = (Resolve-Path -LiteralPath $Path).Path
    $edit = $filename.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $editCondition)
    foreach ($field in @($edit, $filename)) {
        $pattern = $null
        if ($field -and $field.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$pattern) -and -not $pattern.Current.IsReadOnly) {
            $pattern.SetValue($resolvedPath)
            if ($pattern.Current.Value -eq $resolvedPath) {
                $confirm.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
                return
            }
        }
    }
    # Some shell dialog providers expose the filename host without an editable
    # UI Automation child. Focus the owned dialog and use its File name shortcut.
    $handle = [IntPtr]$dialog.Current.NativeWindowHandle
    if ($handle -eq [IntPtr]::Zero) { throw 'The native file chooser has no window handle.' }
    if ([ExplorerTestWindow]::GetForegroundWindow() -ne $handle) {
        [void][ExplorerTestWindow]::SetForegroundWindow($handle)
        Start-Sleep -Milliseconds 250
    }
    if ([ExplorerTestWindow]::GetForegroundWindow() -ne $handle) {
        throw 'Cannot focus the native file chooser for the application under test.'
    }
    $keys = [regex]::Replace($resolvedPath, '[+^%~(){}\[\]]', { param($match) '{' + $match.Value + '}' })
    [System.Windows.Forms.SendKeys]::SendWait('%n')
    [System.Windows.Forms.SendKeys]::SendWait('^a')
    [System.Windows.Forms.SendKeys]::SendWait($keys)
    [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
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
    $fixture = Join-Path $PSScriptRoot 'fixtures/apache-mixed.log'
    Import-Log $fixture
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
    if (-not $labels.Contains($expected)) { throw 'Expected two matching events from the local file.' }
    Write-Host 'Passed: Windows desktop launch, native file import and two case-insensitive matches.'
}
finally {
    if (-not $app.HasExited) {
        if (-not $app.CloseMainWindow() -or -not $app.WaitForExit(15000)) {
            throw 'The test window did not close normally.'
        }
    }
    $app.Dispose()
}
