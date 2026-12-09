# Partner Center submission: Arduino Repair Tool 0.2.1

Every field Partner Center asks for, filled in. Items marked **DECIDE** need your choice or confirmation, Professor. A short copy-paste version is in `partner-center-copy-paste.txt`.

## 1. Product identity (already reserved)

| Field | Value |
|---|---|
| Product name | Arduino Repair Tool |
| Package/Identity/Name | VidyasagarAcademy.ArduinoRepairTool |
| Package/Identity/Publisher | CN=E5EAB892-17BA-4AC0-A205-3AE9F2BA13DD |
| PublisherDisplayName | Vidyasagar Academy |
| Package Family Name | VidyasagarAcademy.ArduinoRepairTool_z3tqm701my9nc |
| Store ID | 9N4496WQX1N1 |
| Product type | MSIX (desktop app, full trust) |

## 2. Pricing and availability

| Field | Value |
|---|---|
| Markets | All markets (**DECIDE**: keep all, or limit to India first) |
| Visibility | Public audience; discoverable in the Store |
| Schedule | Release as soon as possible after certification |
| Pricing | Free |
| Free trial | Not applicable (free app) |
| Sale pricing | None |
| Organisational licensing | Allow (schools can deploy it) |

## 3. Properties

| Field | Value |
|---|---|
| Category | **Developer tools** (recommended), subcategory **Utilities**. Alternative: **Education**, subcategory **Teaching tools** (**DECIDE**) |
| Why | The app flashes firmware and bootloaders and compiles sketches, so people searching developer tools for Arduino find it. Education fits the audience (students and labs) but most electronics hobbyists browse Developer tools. Either is accepted. |
| Privacy policy URL | `https://github.com/dsvakola/Arduino-Repair-Tool/blob/main/privacy-policy.md` (**the repository must be pushed first** or this link does not exist). Fallback: publish the same text at `https://vsa.edu.in/software/arduino-repair-tool/privacy` (**DECIDE**) |
| Website | https://vsa.edu.in/software/ |
| Support contact | softinquiry@vsa.edu.in |
| Game settings | Not a game |
| Display mode | Not applicable |
| Product declarations | ☑ This app can be installed on alternate drives or removable storage. ☐ Depends on non-Microsoft drivers: leave unticked (CH340 boards need their maker's driver, but the app itself does not install or require one). ☐ This app has been tested to meet accessibility guidelines: tick only if you want to claim it (**DECIDE**). ☐ Pen/ink, Kinect, etc.: no. |

### System requirements

| | Minimum | Recommended |
|---|---|---|
| OS | Windows 10 version 1809 (build 17763) or later, 64-bit | Windows 11 |
| Architecture | x64 | x64 |
| Memory | 4 GB | 8 GB |
| Other | One free USB port; Microsoft Edge WebView2 Runtime (built into Windows 11 and current Windows 10) | Two USB ports for the ISP repair (healthy and faulty board) |

Hardware notes to enter as text: *Needs an Arduino board (Uno R3, Uno SMD, Nano, Mega 2560 or Uno R4) connected by a USB data cable. Bootloader repair needs a second, healthy Arduino Uno R3 and five jumper wires. Verifying and uploading your own sketches needs the Arduino IDE 2 or arduino-cli installed.*

## 4. Age ratings (IARC questionnaire)

Choose the category **"All Other App Types"** (not a game, not a social or browser app). Answers:

| Question (summary) | Answer | Why |
|---|---|---|
| Violence, blood, gore | No | Utility for electronics |
| Fear, horror | No | |
| Sexual content or nudity | No | |
| Crude humour, profanity | No | |
| Controlled substances (drugs, alcohol, tobacco) | No | |
| Gambling or simulated gambling | No | |
| Users can interact or exchange content with each other | No | No accounts, chat or sharing |
| Shares the user's current location with others | No | No location access |
| Allows purchases of digital goods | No | Free, no in-app purchases |
| Unrestricted internet access (built-in browser) | No | No network use; two links open the user's own browser at vsa.edu.in |
| Collects or shares personal information | No | Works offline, stores files only on the PC |

Expected rating: **IARC 3+ / Everyone** in all regions.

## 5. Store listing (English, United States; add English India as the same text if wanted)

**Product name:** Arduino Repair Tool

**Short description** (shown on some pages):
> Diagnose and repair Arduino boards: bootloader repair, Blink test and a simple code editor.

**Description:** paste the "Description" section of `store-description.md` (it already ends with the trademark notice).

**What's new in this version (0.2.1):**
> The Help now opens in its own window, so you can read it beside the main window while you work. The About box is now a proper dialog that keeps the main window locked until it is closed. New icon, a built-in Help with every wiring diagram and its wire table, and a clear trademark notice.

**Product features** (one per line, up to 20):
- Diagnose USB, driver, port and bootloader problems
- Burn a new bootloader with a healthy Uno R3 as ISP programmer
- Illustrated, colour-coded wiring diagrams
- Connection test and chip backup before writing
- Fast Blink test to prove the repair
- Code editor: verify and upload sketches
- Boards plugged in or removed are noticed automatically
- Built-in Help window for students and teachers
- Works offline, collects no data

**Search terms** (up to 7, each up to 30 characters):
Arduino repair · bootloader · ISP programmer · ArduinoISP · Arduino Uno · Arduino Nano · Mega 2560

**Copyright and trademark info:**
> © 2026 Vidyasagar Academy. Arduino is a registered trademark of its respective owner. Arduino Repair Tool is independent software and is not affiliated with, sponsored or endorsed by Arduino. ATmega and AVR are trademarks of Microchip Technology Inc.

**Additional licence terms:** leave empty (standard Microsoft Store licence). Optional text if you want to name the bundled tools:
> Includes avrdude and dfu-util (GNU GPL 2.0 or later) and BOSSA bossac (BSD licence), used unmodified. Their licences and source code addresses are listed in the app under About > Third-party notices and source code.

**Developed by:** Prof. Dattaraj S. Vidyasagar & Prof. Yash D. Vidyasagar, for Vidyasagar Academy

**Screenshots:** the PNG files in `screenshots/`, in file-name order, with the captions from `screenshots/captions.md`.

**Store logos:** `AppTileIcon-300.png` (1:1 app tile icon, 300 × 300), `BoxArt-1080.png` / `BoxArt-2160.png` (1:1 box art, optional, used on Xbox and some pages).

## 6. Packages

Upload `Release\ArduinoRepairTool_0.2.1_Store.msix` (made by `build-msix.bat`, unsigned: the Store signs it). Device family: Windows 10/11 Desktop, minimum 10.0.17763.0. Architecture x64.

## 7. Submission options: notes for certification

Paste into "Notes for certification":

> Arduino Repair Tool diagnoses and repairs Arduino microcontroller boards over USB serial (COM) ports. It works offline and needs no account.
>
> Testing without hardware: start the app; the main window shows "No board found. Connect a board with a USB cable." Help (F1) opens the built-in Help in its own window with wiring diagrams. About shows version and credits. "Write & Upload Code" stays disabled until a COM port is chosen; with any board connected it opens the code editor, where Verify reports that the Arduino IDE or arduino-cli is needed if neither is installed. The ISP repair tab can be stepped through to the wiring page without hardware.
>
> Testing with hardware: connect an Arduino Uno R3 with a USB data cable, choose its COM port and press "Diagnose board". The bundled avrdude reads the bootloader; nothing is written without a confirmation dialog.
>
> The app bundles the open-source command-line tools avrdude, dfu-util and bossac, which it runs to talk to boards over COM and USB DFU.

**Restricted capability justification (runFullTrust):**

> Arduino Repair Tool is a classic Win32 desktop application (Tauri/WebView2) packaged with the Desktop Bridge. It needs full trust to open USB serial (COM) ports and to run the bundled open-source command-line programmers avrdude, dfu-util and bossac, which read and write the flash memory of Arduino boards connected by USB. It makes no network connections, collects no data and does not install drivers or services.

## 8. Open-source compliance (bundled tools)

| Tool | Licence | Source published at | Where the app says so |
|---|---|---|---|
| avrdude 8.3 | GPL-2.0-or-later | https://github.com/avrdudes/avrdude/releases/tag/v8.3 | About > Third-party notices and source code; NOTICE |
| dfu-util 0.11 (Arduino build) | GPL-2.0-or-later | http://dfu-util.sourceforge.net/ | same |
| bossac 1.9.1 (Arduino build) | BSD-3-Clause | https://github.com/shumatech/BOSSA | same |
| Optiboot, STK500v2, ArduinoISP, Blink firmware | GPL-2.0 / LGPL-2.1 | listed in NOTICE and `src-tauri/resources/SOURCES.md` | same |

The tools are used unmodified and run as separate programs, so the app itself is not a derivative work of them. The GPL needs the licence text and a way to get the source: both are in the Third-party notices (full NOTICE text with each source address) and in the Help (About and trademarks section).

## 9. Things only you can decide or confirm, Professor

1. **Push the GitHub repository** before submitting, so the privacy policy link works (or approve the vsa.edu.in fallback page).
2. **Category**: Developer tools > Utilities (recommended) or Education > Teaching tools.
3. **Markets**: all markets or a smaller list.
4. **Accessibility declaration**: tick or leave unticked.
5. **Trademark**: the Store may still question "Arduino" in the product name. The listing, the app and the About box all say it is independent and not endorsed. If the Store objects, the fallback names are "Repair Tool for Arduino Boards" or "Board Repair Tool (for Arduino)". Name reservations are free, so you could reserve one now as a backup.
6. **Privacy policy text**: it now also mentions the Help window position file (see `privacy-policy.md`); confirm it.
7. **Run the Windows App Certification Kit** on the MSIX before uploading (see README, "Microsoft Store package").
