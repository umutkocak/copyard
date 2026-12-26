Copyard for Windows, without an installer

copyard-portable.cmd   Keeps your clips and settings in the folder "data" next to it.
                       Use this one on a USB stick.
copyard.exe            Keeps them in %LOCALAPPDATA%\Copyard, like the installed version.
copyard.com            The same for the terminal. Try "copyard help".

Leave "launch at login" off when you use copyard-portable.cmd. Windows would start
copyard.exe directly, and that one looks for your clips in the other place.

When "launch at login" is on and you move or rename this folder, start copyard.exe once
yourself. After that Windows starts it from the new place.

To update, quit Copyard and unpack the new version over this folder. Your clips and settings
stay as they are.

This program is not signed. Windows may show "Windows protected your PC" when you start it
for the first time. Choose "More info", then "Run anyway".

To remove Copyard, quit it from its icon in the notification area and delete this folder.
If you used copyard.exe directly, delete %LOCALAPPDATA%\Copyard too.

New versions: https://github.com/umutkocak/copyard/releases/latest
Source code and help: https://github.com/umutkocak/copyard
