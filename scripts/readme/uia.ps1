<#
.SYNOPSIS
UI Automation for the README GIF's recording (docs/waves/README-GIF.md): reads commands on stdin and
answers one JSON line each, for the windows of one process (the launcher's egui AccessKit tree).
No mouse or keyboard is used.
.DESCRIPTION
  names              every named element: name, control type, enabled, screen rectangle
  find <name>        the first element with that exact name, or {"found": false};
                     <name>#<n> the n-th (from 0; -1 the last)
  invoke <name>      invokes it (InvokePattern); "at" is the unix time just before the call
Run with Windows PowerShell 5.1 (UIAutomationClient): powershell -File uia.ps1 -ProcId <pid>
#>
param([Parameter(Mandatory)][int]$ProcId)
$ErrorActionPreference = 'Stop'
# names such as "Tetris® Forever" cross the pipes as UTF-8
[Console]::InputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]

function Get-Windows {
    $cond = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $ProcId)
    $A::RootElement.FindAll($scope::Children, $cond)
}

function Get-Info($e) {
    $c = $e.Current
    $r = $c.BoundingRectangle
    @{ name = $c.Name; type = $c.ControlType.ProgrammaticName; enabled = $c.IsEnabled
       rect = @([int]$r.Left, [int]$r.Top, [int]$r.Right, [int]$r.Bottom) }
}

# "<name>" is the first element with that name; "<name>#<n>" the n-th (from 0; -1 the last).
function Find-Named([string]$name) {
    $index = 0
    if ($name -match '^(.*)#(-?\d+)$') { $name, $index = $Matches[1], [int]$Matches[2] }
    $cond = New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $name)
    $all = @(foreach ($w in Get-Windows) { $w.FindAll($scope::Descendants, $cond) })
    if ($all.Count -eq 0 -or $index -ge $all.Count -or -$index -gt $all.Count) { return $null }
    $all[$index]
}

function Get-Unix { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() / 1000.0 }

while ($null -ne ($line = [Console]::In.ReadLine())) {
    $verb, $rest = $line -split ' ', 2
    try {
        $answer = switch ($verb) {
            'names' {
                $any = [System.Windows.Automation.Condition]::TrueCondition
                $all = foreach ($w in Get-Windows) {
                    foreach ($e in $w.FindAll($scope::Descendants, $any)) {
                        if ($e.Current.Name) { Get-Info $e }
                    }
                }
                @{ names = @($all) }
            }
            'find' {
                $e = Find-Named $rest
                if ($e) { (Get-Info $e) + @{ found = $true } } else { @{ found = $false } }
            }
            'invoke' {
                $e = Find-Named $rest
                if (-not $e) { throw "no element named '$rest'" }
                $info = Get-Info $e
                $at = Get-Unix
                $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
                $info + @{ found = $true; at = $at }
            }
            default { throw "unknown command '$verb'" }
        }
    } catch {
        $answer = @{ error = "$_" }
    }
    [Console]::Out.WriteLine(($answer | ConvertTo-Json -Compress -Depth 5))
    [Console]::Out.Flush()
}
