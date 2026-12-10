# Arduino Repair Tool

A Windows utility from Vidyasagar Academy that diagnoses faulty Arduino boards and repairs them. A healthy Arduino Uno R3 is used as an ISP programmer to burn the bootloader of a faulty board, and a Blink test proves the board runs a program.

Developed by: Prof. Dattaraj S. Vidyasagar & Prof. Yash D. Vidyasagar, for Vidyasagar Academy
Website: [vsa.edu.in/software](https://vsa.edu.in/software/)
Email: softinquiry@vsa.edu.in

<p><a href="https://apps.microsoft.com/detail/9N4496WQX1N1"><img src="https://get.microsoft.com/images/en-us%20dark.svg" width="200" alt="Get Arduino Repair Tool from Microsoft"/></a></p>

![Diagnose screen](design/store-assets/screenshots/01-diagnose.png)

## What it does

- **Diagnose.** Reads what Windows sees and asks the board's bootloader. It tells a charge-only cable, a USB fault, a busy port, a missing bootloader and a healthy board apart, and gives step-by-step advice.
- **ISP repair (guided).** Choose the faulty board, load the ISP programmer onto a healthy Uno R3, wire the boards using the illustrated wiring diagram (healthy Uno R3 on the left, the faulty Uno R3, Uno SMD, Nano or Mega 2560 on the right, every wire in its own colour; click it to enlarge), test the connection, then burn the bootloader. The chip contents can be backed up first, and nothing is erased without a preview and confirmation.
- **Blink test.** Uploads a fast Blink (100 ms on, 100 ms off) through the bootloader. A new board usually comes with the 1 second Blink, so the fast blink proves the upload worked. The previous program is backed up first.
- **Code editor.** After a board check, **Write & Upload Code** opens an editor with Arduino IDE colours, line numbers, auto-indent, comment/uncomment and a right-click menu. Paste a sketch from the Arduino IDE or any text file, **Verify** it (click an error to jump to its line) and **Upload** it to the checked board. A board found by the check is named in the port list (for example "Arduino Mega 2560 (CH340)"), and the editor selects it. Saved sketches keep their previous version in the app's `sketch-versions` folder.

- **Help.** Press **Help** or F1 for a built-in guide with a bookmark list, search, the repair overview and every wiring diagram with a table of its wires. Help opens in its own window, so it can sit beside the main window; it remembers where it was placed. The code editor has its own Help button.
- **About.** While the About box is open, the main window cannot be used or closed. Closing the main window also closes Help and the editor, and asks first about unsaved code.
- **No automatic port choice.** The port list never picks a board for you, and boards that are plugged in or removed are noticed within about two seconds.

### Icons

The app icon (a chip with a wrench) is drawn in `design/icon/master.svg`; `design/icon/small.svg` is the simplified drawing used at 16 and 24 px. All files in `src-tauri/icons` are made from them with `pnpm tauri icon design/icon/master.svg` (the 16 and 24 px images in `icon.ico` come from `small.svg`). The MSIX logos are in `packaging/msix/Assets`; the Store description and screenshots are in `design/store-assets`.

### Code editor requirements

Verify and Upload compile with the Arduino compiler already installed on the computer; none is bundled. Install the [Arduino IDE](https://www.arduino.cc/en/software) (1.8 or 2.x) or arduino-cli and open it once. The boards package must be installed in the IDE's Boards Manager (Arduino AVR Boards, MiniCore for the bare ATmega chips, Arduino UNO R4 Boards for the Uno R4). Uploading uses the tools bundled with this app.

## Supported boards

| Board | Diagnose | Burn bootloader (ISP) | Blink |
|---|---|---|---|
| Arduino Uno R3 (ATmega328P, or ATmega8 fallback) | yes | yes | yes |
| Arduino Uno (SMD chip) | yes | yes | yes |
| Arduino Nano | yes | yes | yes |
| Arduino Mega 2560 | yes | yes | yes |
| Arduino Uno R4 Minima / WiFi | USB state | not applicable | in bootloader mode |

Chip replacement is advised for the Uno R3 only (removable DIP chip).

## Using it

1. Install it from the [Microsoft Store](https://apps.microsoft.com/detail/9N4496WQX1N1), or run the installer or the portable EXE.
2. Connect the board and press **Diagnose board**.
3. If the main chip does not answer, open **ISP repair** and follow the steps.

## Building

Requirements: Windows, Rust (stable, MSVC), Node.js, pnpm.

Double-click `build.bat`. It runs `pnpm install` and `pnpm tauri build`, then places these files in the `Release` folder:

- `ArduinoRepairTool_<version>_Setup.exe` (installer)
- `ArduinoRepairTool_<version>_Portable.exe`

### Microsoft Store package (MSIX)

Requirements: the Windows 10/11 SDK (`makeappx.exe`, `makepri.exe`, `signtool.exe`).

Double-click `build-msix.bat`. It builds the release EXE if it is missing, then runs `packaging/msix/make-msix.ps1`, which packs it with the manifest `packaging/msix/AppxManifest.template.xml` and the logos in `packaging/msix/Assets` (made by `tools/make-msix-assets.py`). Output:

- `Release/ArduinoRepairTool_<version>_Store.msix`: unsigned, upload it to Partner Center (the Store signs it).
- Optional (answer **Y**): `Release/ArduinoRepairTool_<version>_Test.msix` signed with a self-signed test certificate, plus `ArduinoRepairTool_TestCertificate.cer`. To install the test package on this PC, first import the `.cer` into *Local Machine > Trusted People* (double-click it, Install Certificate), then double-click the `.msix`. The private key stays in `packaging/msix/test-certificate.pfx`, which is not committed.

Before uploading, run the Windows App Certification Kit on the test package. Store listing text, screenshots and answers for Partner Center are in `design/store-assets`.

For development: `pnpm tauri dev`. Checks: `cargo fmt`, `cargo clippy -- -D warnings`, `cargo test` (in `src-tauri`) and `pnpm exec tsc --noEmit`.

The version is set in `src-tauri/tauri.conf.json`.

## Screenshots

| ISP repair | Help | Wiring diagram |
|---|---|---|
| ![ISP repair](design/store-assets/screenshots/02-isp-choose-board.png) | ![Help](design/store-assets/screenshots/03-help-how-repair-works.png) | ![Wiring](design/store-assets/screenshots/04-help-wiring-diagram.png) |

## Licence

Arduino Repair Tool is free software under the GNU General Public License v3.0; see [`LICENSE`](LICENSE).

## Third-party software

The program bundles avrdude and dfu-util (GPL-2.0-or-later), bossac (BSD-3-Clause), the Optiboot, MiniCore and STK500v2 bootloaders and compiled Arduino example programs. They are used unmodified. See [`NOTICE`](NOTICE) and [`src-tauri/resources/SOURCES.md`](src-tauri/resources/SOURCES.md) for licences, source code addresses and checksums.

## Trademarks

Arduino is a registered trademark of its respective owner. Arduino Repair Tool is independent software by Vidyasagar Academy for Arduino boards. It is not affiliated with, sponsored or endorsed by Arduino; the word Arduino in its name only says which boards it works with. ATmega and AVR are trademarks of Microchip Technology Inc. All other trademarks belong to their respective owners.

## Privacy

See the [privacy policy](https://github.com/dsvakola/Arduino-Repair-Tool/blob/main/privacy-policy.md). The program collects nothing and makes no network connections.
