# Privacy Policy: Arduino Repair Tool

Last updated: 9 December 2026

Arduino Repair Tool is developed by Prof. Dattaraj S. Vidyasagar & Prof. Yash D. Vidyasagar, for Vidyasagar Academy.

## Summary

The program works entirely on your computer. It collects no personal information, sends nothing over the internet and has no accounts, advertising or analytics.

## What the program does with your data

- **USB and serial devices.** To find your Arduino board, the program reads the list of USB and serial devices that Windows reports (names, USB identifiers and port names). This information is used on screen only and is not stored or sent anywhere.
- **Board contents.** When you ask for a repair, the program can save a copy of the program currently stored on your board (a backup) before it is replaced. The backup is a file in the program's data folder on your computer (`%APPDATA%\in.edu.vsa.arduinorepairtool\backups`). It stays on your computer until you delete it.
- **Sketches.** Sketches you write in the code editor are saved only where you choose. Earlier versions of a sketch you overwrite are kept in `%LOCALAPPDATA%\in.edu.vsa.arduinorepairtool\sketch-versions`.
- **Window position.** The size and position of the Help window are remembered in `%APPDATA%\in.edu.vsa.arduinorepairtool\help-window.json`.
- **Tools and firmware.** The programmer tools and firmware files that come with the program are unpacked into `%LOCALAPPDATA%\in.edu.vsa.arduinorepairtool` on first start.

When the program is installed from the Microsoft Store, Windows keeps these folders inside the app's own package folder (`%LOCALAPPDATA%\Packages\VidyasagarAcademy.ArduinoRepairTool_z3tqm701my9nc`) and removes them when the app is uninstalled.

## Network access

The program makes no network connections. Two links in the About box (the Vidyasagar Academy website and e-mail address) open in your own browser or mail program only when you click them. Visiting the website is then governed by that website's own policy.

The installer (not the Microsoft Store version) may download Microsoft WebView2 from Microsoft if your computer does not already have it.

## Removing your data

Uninstall the program and delete the folders `%APPDATA%\in.edu.vsa.arduinorepairtool` and `%LOCALAPPDATA%\in.edu.vsa.arduinorepairtool` to remove everything it has stored. The Microsoft Store version removes its data itself when uninstalled.

## Changes and contact

If this policy changes, the new version will be published with the program. Questions: softinquiry@vsa.edu.in, https://vsa.edu.in/software/
