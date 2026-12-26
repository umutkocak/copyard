<#
.SYNOPSIS
Packs a release build of Copyard for Windows: an installer, a portable zip and a package for
administrators.

.DESCRIPTION
Needs Inno Setup 7, with ISCC.exe in PATH or passed as -InnoSetup. With -Words, the installer also puts
the list of words next to the program, so that nobody has to download it. The package for administrators
(.msi) is only made with -Wix, the folder with the programs of WiX 3.14.

.EXAMPLE
packaging/windows/package.ps1 -Version 0.1.0 -Binary target/release/copyard.exe -Licenses THIRD-PARTY-LICENSES.txt -Output dist
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Binary,
    [Parameter(Mandatory)] [string] $Licenses,
    [Parameter(Mandatory)] [string] $Output,
    [string] $Words,
    [string] $InnoSetup = 'iscc',
    [string] $Wix
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3.0
Add-Type -AssemblyName System.IO.Compression.FileSystem, System.Drawing
# Windows PowerShell 5.1 would write folder names with backslashes, against the zip format.
[AppContext]::SetSwitch('Switch.System.IO.Compression.ZipFile.UseBackslash', $false)

$root = Resolve-Path (Join-Path $PSScriptRoot '../..')
$Binary = Resolve-Path $Binary
# The program for the console is built together with the other one.
$Console = Resolve-Path (Join-Path (Split-Path $Binary) 'copyard-cli.exe')
$Licenses = Resolve-Path $Licenses
$Output = (New-Item -ItemType Directory -Force -Path $Output).FullName

# Git checks text files out with Unix line ends, which cmd.exe does not handle reliably.
function Copy-TextFile([string] $Source, [string] $Target) {
    $text = [IO.File]::ReadAllText($Source) -replace "`r?`n", "`r`n"
    [IO.File]::WriteAllText($Target, $text)
}

function New-WorkFolder {
    New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName()))
}

function New-PortableZip {
    $work = New-WorkFolder
    try {
        $folder = (New-Item -ItemType Directory -Path (Join-Path $work 'Copyard')).FullName
        Copy-Item $Binary (Join-Path $folder 'copyard.exe')
        Copy-Item $Console (Join-Path $folder 'copyard.com')
        Copy-TextFile "$PSScriptRoot/copyard-portable.cmd" "$folder/copyard-portable.cmd"
        Copy-TextFile "$PSScriptRoot/README-portable.txt" "$folder/README.txt"
        Copy-TextFile "$root/LICENSE" "$folder/LICENSE.txt"
        Copy-TextFile $Licenses "$folder/THIRD-PARTY-LICENSES.txt"

        $zip = Join-Path $Output 'Copyard-windows-x64-portable.zip'
        if (Test-Path $zip) { Remove-Item $zip }
        $level = [IO.Compression.CompressionLevel]::Optimal
        [IO.Compression.ZipFile]::CreateFromDirectory($folder, $zip, $level, $true)
    }
    finally {
        Remove-Item $work -Recurse -Force
    }
}

function New-Installer {
    $values = "/DVersion=$Version", "/DBinary=$Binary", "/DConsole=$Console", "/DLicenses=$Licenses", "/DOutput=$Output"
    if ($Words) { $values += "/DWords=$(Resolve-Path $Words)" }
    & $InnoSetup /Qp $values (Join-Path $PSScriptRoot 'copyard.iss')
    if ($LASTEXITCODE -ne 0) { throw "Inno Setup ended with exit code $LASTEXITCODE" }
}

function New-Package {
    $work = New-WorkFolder
    try {
        Copy-TextFile "$root/LICENSE" "$work/license.txt"
        Copy-TextFile $Licenses "$work/licenses.txt"
        foreach ($name in 'side', 'top') {
            $image = [Drawing.Image]::FromFile("$PSScriptRoot/images/msi-$name.png")
            $image.Save("$work/$name.bmp", [Drawing.Imaging.ImageFormat]::Bmp)
            $image.Dispose()
        }
        $values = @(
            # Windows Installer knows no versions like "1.0.0-rc.1".
            "-dVersion=$($Version -replace '-.*')", "-dRoot=$root", "-dBinary=$Binary", "-dConsole=$Console",
            "-dLicense=$work\license.txt", "-dLicenses=$work\licenses.txt", "-dSide=$work\side.bmp", "-dTop=$work\top.bmp"
        )
        $extensions = '-ext', 'WixUIExtension', '-ext', 'WixUtilExtension'
        & "$Wix/candle.exe" -nologo -arch x64 $values $extensions -out "$work\copyard.wixobj" "$PSScriptRoot\copyard.wxs"
        if ($LASTEXITCODE -ne 0) { throw "candle ended with exit code $LASTEXITCODE" }
        # The rule that is left out wants another number for every package. See "AllowSameVersionUpgrades".
        & "$Wix/light.exe" -nologo -spdb -sice:ICE61 -cultures:en-us -loc "$PSScriptRoot\copyard.wxl" $extensions `
            -out "$Output\Copyard-windows-x64.msi" "$work\copyard.wixobj"
        if ($LASTEXITCODE -ne 0) { throw "light ended with exit code $LASTEXITCODE" }
    }
    finally {
        Remove-Item $work -Recurse -Force
    }
}

New-PortableZip
New-Installer
if ($Wix) { New-Package }
