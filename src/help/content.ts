/**
 * The Help text. Static HTML written for this program (no user input), so it is safe to
 * insert. Placeholders filled in by help.ts:
 *   <div data-wiring="ID"></div>     the same wiring diagram the ISP repair step shows
 *   <div data-wire-table="ID"></div> the wire table for that board, from the same data
 *   <div data-repair-flow></div>     the "how the repair works" picture
 * Links to other sections use href="#section-id".
 */

export interface HelpSection {
  id: string;
  title: string;
  /** Indented under the previous top-level entry in the bookmark list. */
  sub?: boolean;
  html: string;
}

export const WIRING_IDS = ["uno-r3", "uno-smd", "nano", "mega"] as const;

const wiringSection = (id: string, title: string, faulty: string, notes: string, mistakes: string): HelpSection => ({
  id: `wiring-${id}`,
  title,
  sub: true,
  html: `
<p>The <strong>healthy Arduino Uno R3</strong> (left) is the programmer. The <strong>${faulty}</strong> (right) is the faulty board that gets the new bootloader. Click the diagram to enlarge it.</p>
<div class="help-diagram" data-wiring="${id}"></div>
<h4>Every wire</h4>
<div data-wire-table="${id}"></div>
${notes}
<h4>Common mistakes</h4>
<ul>${mistakes}</ul>`,
});

export const SECTIONS: HelpSection[] = [
  {
    id: "welcome",
    title: "Welcome",
    html: `
<p><strong>Arduino Repair Tool</strong> finds out why an Arduino board does not work and, when the main chip has lost its bootloader, repairs it. It is written for students, teachers and lab staff: every step is explained, and nothing is written to a board without asking you first.</p>
<h4>What it does</h4>
<ul>
<li><strong>Diagnose</strong>: looks at what Windows sees on USB and asks the board's bootloader to answer. It tells a charge-only cable, a missing driver, a busy port, a missing bootloader and a healthy board apart, and says what to do next.</li>
<li><strong>ISP repair</strong>: burns a new bootloader into a faulty board, using a healthy Arduino Uno R3 as the programmer. A guided page shows the exact wiring.</li>
<li><strong>Blink test</strong>: uploads a fast blink (100 ms) that proves the board runs a new program.</li>
<li><strong>Code editor</strong>: write or paste a sketch, verify it and upload it to the board you checked.</li>
</ul>
<p>New here? Read <a href="#before">Before you start</a>, then follow the <a href="#quick">Quick start</a>.</p>`,
  },
  {
    id: "before",
    title: "Before you start",
    html: `
<h4>What you need</h4>
<ul>
<li>A <strong>USB data cable</strong>. Many cheap cables only charge and have no data wires. If a phone cannot copy files through the cable, the cable cannot program a board either.</li>
<li>For a repair: a <strong>healthy Arduino Uno R3</strong> (the programmer), a second USB cable, and <strong>five jumper wires</strong> (male to male, or male to female for the Nano).</li>
<li>The <strong>driver</strong> for the board's USB chip. Original boards work with the driver that comes with Windows or the Arduino IDE. Many clone boards use a <strong>CH340</strong> chip that needs the CH340 driver.</li>
</ul>
<h4>What is a bootloader?</h4>
<p>A bootloader is a tiny program kept at the end of the main chip's memory. When the board is reset, it listens on the USB port for a moment. If the Arduino IDE (or this app) sends a new sketch, the bootloader writes it into memory. Without a bootloader the board cannot be programmed over USB, even though it may still power up.</p>
<p>The bootloader can be lost by a wrong upload setting, an interrupted upload, electrical damage, or a new blank chip. It is put back by <strong>ISP programming</strong>: a second board writes directly into the chip through five wires.</p>
<h4>Healthy and faulty</h4>
<ul>
<li><strong>Healthy</strong>: the bootloader answered. The board can take a sketch over USB.</li>
<li><strong>Faulty</strong>: Windows sees the board but the main chip does not answer, or the USB part itself does not work. The diagnosis says which.</li>
</ul>
<p class="help-tip">Do not connect anything to the board's pins while you diagnose it. Remove shields and wires first.</p>`,
  },
  {
    id: "quick",
    title: "Quick start",
    html: `
<ol>
<li>Connect the board to the computer with a USB data cable.</li>
<li>Open the <strong>Diagnose</strong> tab. The board appears in the <strong>Port</strong> list by itself within about two seconds (or press <strong>Refresh</strong>).</li>
<li>Choose the board's <strong>COM port</strong> in the list. Nothing is chosen for you, so you always know which board is checked. Until you choose a port, <strong>Diagnose board</strong> stays grey.</li>
<li>Press <strong>Diagnose board</strong>. The check only reads; it never writes to the board.</li>
<li>Read the result card and follow its steps. See <a href="#results">Understanding the results</a>.</li>
</ol>
<p><strong>Which COM port is my board?</strong> Unplug it: the port that disappears from the list was the board. Plug it in again and choose that port.</p>
<p>If you unplug the board that is selected, the list goes back to "Select a COM port...", the old result is cleared and the status bar says the port is not connected any more.</p>`,
  },
  {
    id: "results",
    title: "Understanding the results",
    html: `
<table class="help-table">
<thead><tr><th>Result</th><th>What it means</th><th>What to do</th></tr></thead>
<tbody>
<tr><td>Board is healthy</td><td>The bootloader answered. The chip and its signature are shown.</td><td>Upload the <a href="#blink">Blink test</a> to prove a program runs, or open <a href="#editor">Write &amp; Upload Code</a>.</td></tr>
<tr><td>Board is detected but the main chip does not answer</td><td>The USB part works, but the bootloader is missing or the main chip is damaged.</td><td>Burn the bootloader with <a href="#isp">ISP repair</a>. On an Uno R3 the removable chip can also be replaced.</td></tr>
<tr><td>Port is busy or unavailable</td><td>Another program has the port open.</td><td>Close the Arduino IDE, Serial Monitor and similar programs, unplug and reconnect, then check again.</td></tr>
<tr><td>No board detected</td><td>Windows sees nothing on USB.</td><td>Try a data cable and another USB port on the computer itself (no hub). Look for the ON LED.</td></tr>
<tr><td>Driver missing for the board's USB chip</td><td>Windows sees the USB chip but has no driver.</td><td>Install the driver (CH340 for most clones), reconnect and check again.</td></tr>
<tr><td>USB device could not be identified</td><td>The USB chip or cable does not talk properly.</td><td>Try another cable and port. If it stays, the USB part is damaged; the main chip can still be programmed with ISP repair.</td></tr>
<tr><td>The USB chip has lost its program</td><td>On boards with an ATmega16U2 USB chip, that chip's own firmware is gone (DFU mode).</td><td>Follow the steps shown; the main chip itself may be fine.</td></tr>
<tr><td>Uno R4 detected / Uno R4 is in bootloader mode</td><td>An Uno R4 Minima or WiFi. It has a different chip that does not use ISP repair.</td><td>Double-tap its reset button for bootloader mode, then upload the Blink test.</td></tr>
<tr><td>The check took too long / Check cancelled</td><td>The board did not finish answering in time, or you stopped it.</td><td>Unplug, reconnect and check again; try another USB port.</td></tr>
</tbody></table>
<p>Right-click the result card to copy the diagnosis, for example to send it to a teacher. Open <strong>Technical details</strong> to see the raw log.</p>`,
  },
  {
    id: "blink",
    title: "Blink test",
    html: `
<p>After a healthy check (or a repair) the result card offers <strong>Upload Blink test (100 ms)</strong>. It writes a tiny program that switches the LED on pin 13 (marked <strong>L</strong>) on for 100 ms and off for 100 ms: a fast, even flicker.</p>
<h4>Why 100 ms?</h4>
<p>New boards come with the normal Blink sketch, which blinks once per second. If the LED blinked slowly before and blinks fast after the upload, you have seen with your own eyes that a <strong>new</strong> program was written and runs. A slow blink after the test means the upload did not happen.</p>
<h4>What to watch</h4>
<ul>
<li>During the upload the RX and TX LEDs flicker.</li>
<li>Afterwards only the <strong>L</strong> LED blinks fast.</li>
<li>Leave <strong>Save a backup of the current program first</strong> ticked: the old program is saved in the backups folder before anything is written.</li>
</ul>`,
  },
  {
    id: "how",
    title: "How the repair works",
    html: `
<p>Read this once before your first repair. The app does six things, always in this order, and asks you before every step that writes to a board.</p>
<div data-repair-flow></div>
<ol>
<li><strong>Diagnose</strong> the faulty board: the result says "the main chip does not answer".</li>
<li><strong>Load the ISP programmer</strong> on a healthy Uno R3. This replaces the sketch on the healthy board with <em>ArduinoISP</em>, a program that turns the Uno into a chip programmer. The healthy board itself is not harmed and can take normal sketches again later.</li>
<li><strong>Wire</strong> the two boards with five wires, exactly as the <a href="#wiring">wiring diagram</a> shows.</li>
<li><strong>Test the connection</strong>: the programmer reads the faulty chip's signature. Nothing is written yet.</li>
<li><strong>Burn the bootloader</strong>: the app shows what it will write, can back up the chip first, then writes the bootloader and its settings (fuses).</li>
<li><strong>Blink test</strong>: connect the repaired board on its own and upload the fast Blink to prove it works.</li>
</ol>`,
  },
  {
    id: "isp",
    title: "ISP repair step by step",
    html: `
<p>Open the <strong>ISP repair</strong> tab. The page has six steps; <strong>Next</strong> only becomes available when the current step is done.</p>
<h4>Safety checklist</h4>
<ul class="help-check">
<li>Both boards are on a dry, non-metal surface. No loose wires touch the boards.</li>
<li>No wire from 5V, 3.3V or VIN. Each board is powered by its own USB cable.</li>
<li>The GND wire is connected.</li>
<li>You know which board is healthy and which is faulty. Label them if needed.</li>
<li>The Arduino IDE and Serial Monitor are closed.</li>
</ul>
<ol class="help-steps">
<li><strong>Faulty board</strong>: choose the board to repair (Uno R3, Uno SMD, Nano or Mega 2560).</li>
<li><strong>Programmer board</strong>: connect only the healthy Uno R3, choose its COM port and press <strong>Load ISP programmer</strong>. If ArduinoISP is already on it, press <strong>Already loaded: check it</strong>. Only an Uno R3 can be the programmer.</li>
<li><strong>Wiring</strong>: unplug both boards, connect the five wires as shown, then tick <strong>I have connected every wire exactly as shown</strong>.</li>
<li><strong>Test connection</strong>: plug the healthy Uno into this computer, and the faulty board into its own USB cable (computer or phone charger) so that its ON LED is lit. Then press <strong>Test connection</strong>. The signature of the faulty chip must be found.</li>
<li><strong>Burn bootloader</strong>: read the plan, keep <strong>Save a backup of the chip's current contents first</strong> ticked, then confirm. Do not unplug anything until it finishes (about a minute).</li>
<li><strong>Finish</strong>: remove the wires, connect the repaired board by itself, choose its COM port and press <strong>Check repaired board</strong>, then upload the Blink test.</li>
</ol>
<p>If the test cannot find the chip, see <a href="#trouble">Troubleshooting</a>.</p>`,
  },
  {
    id: "wiring",
    title: "Wiring diagrams",
    html: `
<p>Every repair uses five wires between the <strong>healthy Uno R3 programmer</strong> and the <strong>faulty board</strong>. The diagrams here are the same ones the ISP repair page draws, from the same data, so they always agree.</p>
<h4>About the two USB cables</h4>
<ul>
<li><strong>Cable 1 (healthy Uno to computer)</strong> carries the commands from the app to ArduinoISP and powers the healthy Uno.</li>
<li><strong>Cable 2 (faulty board)</strong> only powers the faulty board, from the computer or a phone charger; its ON LED must be lit. No data goes through it during the repair, which is why there is no 5V wire between the boards. After the repair you use this cable alone to check the board and upload the Blink test.</li>
</ul>
<h4>Why GND to GND?</h4>
<p>A signal is a voltage measured against ground. Two boards on different USB cables do not automatically share the same 0 V reference. The GND wire joins them, so a "high" from one board is a "high" for the other. Without it the test fails or gives random signatures.</p>
<h4>Before you press Test connection</h4>
<ul class="help-check">
<li>Count the wires: exactly five.</li>
<li>Follow each wire with your finger from one pin to the other and compare it with the table.</li>
<li>D10 on the healthy board goes to <strong>RESET</strong> on the faulty board, not to D10.</li>
<li>No wire on 5V, 3.3V or VIN.</li>
<li>Both ON LEDs are lit.</li>
</ul>
<p>Choose your board: <a href="#wiring-uno-r3">Uno R3</a>, <a href="#wiring-uno-smd">Uno SMD</a>, <a href="#wiring-nano">Nano</a>, <a href="#wiring-mega">Mega 2560</a>.</p>`,
  },
  wiringSection(
    "uno-r3",
    "Uno R3 (DIP chip)",
    "Arduino Uno R3 with the removable chip",
    `<p>The 6-pin ICSP header next to the main chip carries the same SCK, MISO and MOSI signals and can be used instead of D13, D12 and D11. Keep RESET and GND as shown.</p>`,
    `<li>RESET wire on D10 of the faulty board instead of its RESET pin.</li><li>Wires shifted by one hole on the digital header.</li><li>Healthy and faulty boards swapped: the ArduinoISP board must be the one on cable 1.</li>`,
  ),
  wiringSection(
    "uno-smd",
    "Uno SMD",
    "Arduino Uno with the small soldered (SMD) chip",
    `<p>On this board the reset pin is labelled <strong>RES</strong>. The chip is soldered, so chip replacement is not advised; burning the bootloader is the repair.</p>`,
    `<li>Looking for a pin labelled RESET: on this board it is RES on the power header.</li><li>Wires shifted by one hole on the digital header.</li>`,
  ),
  wiringSection(
    "nano",
    "Nano",
    "Arduino Nano",
    `<p>Use the Nano's header pins. Its reset pin is labelled <strong>RST</strong>. A Nano on a breadboard is easiest: put the jumper wires in the same breadboard rows as the pins.</p>`,
    `<li>Counting pins from the wrong end: read the printed labels, not the position.</li><li>Using the second RST pin is fine; both RST pins are the same.</li><li>Breadboard rows not matching the pins (one row off).</li>`,
  ),
  wiringSection(
    "mega",
    "Mega 2560",
    "Arduino Mega 2560",
    `<p>On the Mega the SPI pins are <strong>D52 (SCK)</strong>, <strong>D50 (MISO)</strong> and <strong>D51 (MOSI)</strong>, at the far end of the double header, not D13, D12 and D11. The 6-pin ICSP header near the USB socket carries the same signals. Burning the Mega's larger bootloader takes a little longer.</p>`,
    `<li>Using D13, D12 and D11 on the Mega side: they are ordinary pins on the Mega.</li><li>Mixing up D50 and D51 (MISO and MOSI).</li>`,
  ),
  {
    id: "editor",
    title: "Code editor",
    html: `
<p>After a board check, <strong>Write &amp; Upload Code</strong> opens the code editor for the board that was checked. The editor always uploads to the port shown at its top; if that board is unplugged, Upload turns off until the board is checked again.</p>
<ul>
<li><strong>Writing</strong>: colours like the Arduino IDE, line numbers, automatic indent, <strong>Ctrl+/</strong> to comment or uncomment lines.</li>
<li><strong>Paste</strong> a sketch from the Arduino IDE, a web page or a text file with Ctrl+V or the right-click menu.</li>
<li><strong>Verify</strong> compiles the sketch and lists errors; click an error to jump to its line.</li>
<li><strong>Upload</strong> compiles and writes the sketch to the checked board. Keep <strong>Backup first</strong> ticked to save the old program.</li>
<li><strong>Save / Open</strong>: sketches are .ino files. Every save keeps the previous version in the sketch-versions folder.</li>
</ul>
<p class="help-tip"><strong>Verify and Upload need the Arduino IDE (1.8 or 2.x) or arduino-cli</strong> installed and opened once, with the board package installed in its Boards Manager. This app uses that compiler; it does not bring its own.</p>`,
  },
  {
    id: "boards",
    title: "Supported boards",
    html: `
<table class="help-table">
<thead><tr><th>Board</th><th>Diagnose</th><th>ISP repair</th><th>Blink test</th></tr></thead>
<tbody>
<tr><td>Arduino Uno R3 (ATmega328P; ATmega8 also recognised)</td><td>Yes</td><td>Yes</td><td>Yes</td></tr>
<tr><td>Arduino Uno (SMD chip)</td><td>Yes</td><td>Yes</td><td>Yes</td></tr>
<tr><td>Arduino Nano (new and old bootloader)</td><td>Yes</td><td>Yes</td><td>Yes</td></tr>
<tr><td>Arduino Mega 2560</td><td>Yes</td><td>Yes</td><td>Yes</td></tr>
<tr><td>Arduino Uno R4 Minima / WiFi</td><td>USB state</td><td>Not needed</td><td>In bootloader mode</td></tr>
</tbody></table>
<p>Clone boards with a CH340 USB chip work the same way once the CH340 driver is installed. Only the Uno R3 has a removable chip that can simply be replaced.</p>`,
  },
  {
    id: "trouble",
    title: "Troubleshooting",
    html: `
<dl class="help-dl">
<dt>The board does not appear at all</dt><dd>Most often a charge-only cable. Try a cable that copies files from a phone, and a USB port on the computer itself.</dd>
<dt>Port is busy</dt><dd>Close the Arduino IDE, its Serial Monitor, Cura, PuTTY or any other program that may hold COM ports. Unplug and reconnect.</dd>
<dt>Driver missing / CH340</dt><dd>Install the CH340 driver for clone boards (or the Arduino IDE for original boards), reconnect, and check again.</dd>
<dt>Bootloader missing</dt><dd>"The main chip does not answer" means ISP repair. Follow <a href="#how">How the repair works</a>.</dd>
<dt>Upload fails after a healthy check</dt><dd>Check that the right board is chosen in the editor, that no Serial Monitor is open, and that nothing is connected to pins 0 and 1.</dd>
<dt>Test connection finds no chip, or the signature is 000000 or FFFFFF</dt><dd>A wire is wrong or loose, GND is missing, or RESET goes to the wrong pin. Recheck the <a href="#wiring">wiring</a>. Make sure the healthy board runs ArduinoISP (step 2).</dd>
<dt>Nano with the old bootloader</dt><dd>Older Nanos answer at a lower speed. The diagnosis tries both speeds and says which one answered; the board is then named "Arduino Nano (old bootloader)". In the Arduino IDE choose Processor "ATmega328P (Old Bootloader)" for such boards.</dd>
<dt>Mega 2560 is not repaired</dt><dd>Use D50, D51 and D52 (or the ICSP header) on the Mega, not D11 to D13.</dd>
<dt>Uno R4 does not take an upload</dt><dd>Double-tap its reset button: the L LED fades in and out (bootloader mode). The Uno R4 Minima needs the Arduino UNO R4 driver from the Arduino IDE.</dd>
</dl>`,
  },
  {
    id: "keys",
    title: "Keyboard shortcuts",
    html: `
<table class="help-table">
<thead><tr><th>Keys</th><th>Where</th><th>Does</th></tr></thead>
<tbody>
<tr><td>F1</td><td>Everywhere</td><td>Open this Help</td></tr>
<tr><td>Esc</td><td>Help, dialogs</td><td>Close</td></tr>
<tr><td>Ctrl+F</td><td>Help</td><td>Search the Help</td></tr>
<tr><td>Alt+Left / Alt+Right</td><td>Help</td><td>Previous / next section</td></tr>
<tr><td>Ctrl+R</td><td>Editor</td><td>Verify</td></tr>
<tr><td>Ctrl+U</td><td>Editor</td><td>Upload</td></tr>
<tr><td>Ctrl+N / Ctrl+O</td><td>Editor</td><td>New / Open sketch</td></tr>
<tr><td>Ctrl+S / Ctrl+Shift+S</td><td>Editor</td><td>Save / Save As</td></tr>
<tr><td>Ctrl+/</td><td>Editor</td><td>Comment or uncomment the selected lines</td></tr>
<tr><td>Ctrl+Z / Ctrl+Y</td><td>Editor</td><td>Undo / Redo</td></tr>
<tr><td>Tab / Shift+Tab</td><td>Editor</td><td>Indent / unindent</td></tr>
</tbody></table>`,
  },
  {
    id: "faq",
    title: "FAQ",
    html: `
<dl class="help-dl">
<dt>Can the check damage my board?</dt><dd>No. Diagnose only reads. Every action that writes (Load ISP programmer, Burn, Blink, Upload) asks first, and the old contents can be backed up.</dd>
<dt>Will the healthy Uno be harmed?</dt><dd>No. Its sketch is replaced by ArduinoISP. Upload any normal sketch later and it is an ordinary Uno again.</dd>
<dt>Why does nothing get selected in the Port list?</dt><dd>So that you always decide which board is checked or written to. With two boards connected, guessing would be dangerous.</dd>
<dt>Do I need the internet?</dt><dd>No. The app works offline and sends nothing anywhere.</dd>
<dt>Where are backups kept?</dt><dd>In the app's backups folder. The burn and Blink result cards have a button to open it.</dd>
<dt>Can I repair the USB chip (16U2 or CH340) itself?</dt><dd>Not with this app. The main chip can still be programmed through ISP even when the USB part is damaged.</dd>
</dl>`,
  },
  {
    id: "about",
    title: "About and trademarks",
    html: `
<p><strong>Arduino Repair Tool</strong> by Vidyasagar Academy.<br>Developed by Prof. Dattaraj S. Vidyasagar &amp; Prof. Yash D. Vidyasagar, for Vidyasagar Academy.<br>Website: vsa.edu.in/software &middot; Email: softinquiry@vsa.edu.in</p>
<p>The app includes avrdude, bossac and dfu-util (GPL), the ArduinoISP sketch and the Optiboot and STK500v2 bootloaders. Their licences are listed under <strong>About &gt; Third-party notices</strong>.</p>
<p>The trademark notice is at the end of this page.</p>`,
  },
];
