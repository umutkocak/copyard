<#
.SYNOPSIS
Installs both packages for Windows, asks each copy of Copyard for its version and removes them again.

.DESCRIPTION
For the computers of GitHub. It needs an administrator, and it would remove a Copyard that is already
installed.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Packages
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
$Packages = Resolve-Path $Packages

function Start-Setup([string] $Program, [string[]] $Words) {
    $process = Start-Process $Program $Words -Wait -PassThru
    if ($process.ExitCode -ne 0) { throw "$Program ended with exit code $($process.ExitCode)" }
}

# In a new terminal "copyard" is a command, so the folder has to be in one of the two lists.
function Test-Copy([string] $What, [string] $Folder, [string] $Scope) {
    $answer = & "$Folder/copyard.com" --version
    "$What says: $answer"
    if ($answer -ne "Copyard $Version") { throw 'This is another version.' }
    $places = [Environment]::GetEnvironmentVariable('Path', $Scope) -split ';' | ForEach-Object { $_.TrimEnd('\') }
    if ($places -notcontains $Folder) { throw "$Folder is not in the path." }
}

function Test-Gone([string] $Folder) {
    if (Test-Path "$Folder/copyard.exe") { throw "$Folder still has Copyard in it." }
}

$folder = "$env:ProgramFiles\Copyard"
$package = "`"$Packages\Copyard-windows-x64.msi`""
Start-Setup 'msiexec.exe' '/i', $package, '/quiet', '/norestart'
Test-Copy 'The package' $folder 'Machine'
Start-Setup 'msiexec.exe' '/x', $package, '/quiet', '/norestart'
Test-Gone $folder

$folder = "$env:LOCALAPPDATA\Programs\Copyard"
Start-Setup "$Packages\Copyard-windows-x64-setup.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
Test-Copy 'The installer' $folder 'User'
Start-Setup "$folder\unins000.exe" '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
Test-Gone $folder
