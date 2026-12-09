# Privacy Policy: Arduino Repair Tool

**Publisher:** Vidyasagar Academy
**Applies to:** Arduino Repair Tool for Windows, version 0.2.1 and later (installer, portable and Microsoft Store editions)
**Effective date:** 9 December 2026

Arduino Repair Tool is developed by Prof. Dattaraj S. Vidyasagar & Prof. Yash D. Vidyasagar, for Vidyasagar Academy.

## In short

Arduino Repair Tool works entirely on your own computer.

- It does **not** collect, store or share any personal information.
- It makes **no network connections**. It has no accounts, advertising, analytics or telemetry, and it does not report crashes or usage.
- Your sketches and your board backups **never leave your computer**.

## What the program uses on your computer

- **USB and serial ports.** To find your Arduino board, the program reads the list of USB and serial devices that Windows reports (device names, USB vendor and product numbers, COM port names). It talks to your board only through the port you choose. This information is shown on screen and is not saved.
- **Programmer tools.** The program includes the open-source tools avrdude, dfu-util and bossac. They run only on your computer to read and write the memory of your board.
- **Files you open or save.** The code editor reads and writes only the sketch files you pick in the Open and Save dialogs.
- **Arduino compiler (Verify and Upload in the code editor).** To compile a sketch, the program runs the Arduino IDE or arduino-cli that you have already installed. That software is not part of Arduino Repair Tool, and its own privacy terms apply to it.

## What the program stores, and where

All of these files stay on your computer.

| What | Why | Installer and portable editions |
|---|---|---|
| Board backups | A copy of the program on your board, saved before a repair or upload replaces it, so you can restore it | `%APPDATA%\in.edu.vsa.arduinorepairtool\backups` |
| Help window position | So the Help window opens where you left it | `%APPDATA%\in.edu.vsa.arduinorepairtool\help-window.json` |
| Earlier sketch versions | The previous copy of a sketch you overwrite with Save | `%LOCALAPPDATA%\in.edu.vsa.arduinorepairtool\sketch-versions` |
| Programmer tools and firmware | Unpacked from the program on first start | `%LOCALAPPDATA%\in.edu.vsa.arduinorepairtool\runtime\<version>` |
| Compiler work files | Temporary files made while compiling a sketch | `%TEMP%\in.edu.vsa.arduinorepairtool\editor` |

**Microsoft Store edition.** Windows keeps the `%APPDATA%` and `%LOCALAPPDATA%` folders above inside the app's own package folder, `%LOCALAPPDATA%\Packages\VidyasagarAcademy.ArduinoRepairTool_z3tqm701my9nc\LocalCache`, and deletes them when you uninstall the app. The **Open backups folder** button always opens the real folder.

## Links and downloads

- The **Website** and **Email** links in the About box open your own web browser or mail program, and only when you click them. After that, the policy of that website or mail service applies.
- The installer edition (not the Store or portable edition) may download Microsoft WebView2 from Microsoft if Windows does not already have it. Microsoft's privacy statement applies to that download.

## Children

The program is suitable for students and classroom use. It collects no information from anyone, including children.

## Deleting your data

- **Microsoft Store edition:** uninstall the app. Windows removes all of its data.
- **Installer edition:** uninstall the program, then delete `%APPDATA%\in.edu.vsa.arduinorepairtool` and `%LOCALAPPDATA%\in.edu.vsa.arduinorepairtool`.
- **Portable edition:** delete the EXE and the same two folders.

Sketches you saved yourself stay wherever you saved them.

## Changes to this policy

If this policy changes, the new version will be published at this address with a new effective date: https://github.com/dsvakola/Arduino-Repair-Tool/blob/main/privacy-policy.md

## Contact

Vidyasagar Academy
E-mail: softinquiry@vsa.edu.in
Website: https://vsa.edu.in/software/

---

Arduino is a registered trademark of its respective owner. Arduino Repair Tool is independent software by Vidyasagar Academy. It is not affiliated with, sponsored or endorsed by Arduino.
