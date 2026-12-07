# Bundled third-party files

| File | Source | Licence |
|---|---|---|
| avrdude/avrdude.exe, avrdude.conf | avrdude v8.3, windows-x64 release, https://github.com/avrdudes/avrdude/releases/tag/v8.3 (source: same page) | GPL-2.0-or-later (COPYING.txt) |
| firmware/optiboot_atmega328.hex | Optiboot, from the Arduino AVR core 1.8.x bootloaders folder | GPL-2.0-or-later |
| firmware/optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex | MiniCore 3.1.3 (MCUdude), https://github.com/MCUdude/MiniCore | LGPL-2.1 / Optiboot GPL |
| firmware/arduinoisp_uno.hex | ArduinoISP example sketch compiled for Uno (Arduino AVR core 1.8.x) | LGPL-2.1 |
| firmware/blink_uno.hex | Blink example sketch compiled for Uno (Arduino AVR core 1.8.x) | LGPL-2.1 |
| firmware/blink_atmega8.hex | Blink example compiled with MiniCore 3.1.3 for ATmega8, 16 MHz external, no bootloader | LGPL-2.1 |
| firmware/stk500boot_v2_mega2560.hex | STK500v2 bootloader for the Mega 2560, Arduino AVR core 1.8.x | GPL-2.0-or-later |
| firmware/blink_mega.hex | Blink example compiled for Mega 2560 (Arduino AVR core 1.8.x) | LGPL-2.1 |
| firmware/blink_r4_minima.bin, blink_r4_wifi.bin | Blink example compiled with the Arduino UNO R4 core (renesas_uno 1.6.0) | LGPL-2.1 |
| r4/dfu-util.exe | dfu-util 0.11-arduino4 (Arduino build), http://dfu-util.sourceforge.net | GPL-2.0-or-later (COPYING-GPL-2.0.txt) |
| r4/bossac.exe | BOSSA 1.9.1 (Arduino build), https://github.com/shumatech/BOSSA | BSD-3-Clause (BOSSA-LICENSE.txt) |

SHA-256 of the files at the time of bundling:

```
525533521be9bb77ee92dfd86fb49fe4ffdce05196ddcb4e8506fe49754f35c8  avrdude/avrdude.exe
e75250cffc416f0b6be6bb8491a0f075f45ec7c6673a56a60a15d63586f164ec  avrdude/avrdude.conf
3fe5f1e25110ba20ca8ec7b520c1146417bcf864c80ebd960edeb16efa5b9a61  firmware/optiboot_atmega328.hex
8c9cf5a88e13f62223044417a26fe24c6d187f7aa56d4b3dc7f35dbb4a0f6656  firmware/optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex
cbba617412b45e4c81853d7e47526411b52345185ed2456772b80797d5ed7a8d  firmware/arduinoisp_uno.hex
b0486f73bf131e0d2b2cc49db0591a8cf96aa885c3ea7405a7d58d61fe86c7d0  firmware/blink_uno.hex
2b9330b90e3c75c7a2335c9614babb6b3f09375e069fdfa3b8a9d0eef181e406  firmware/blink_atmega8.hex
b37f56750291cee4baa33c5d03426160d03a67d622561905adcc4247e2c1a01f  r4/dfu-util.exe
4efa0e974ac7f5f218f118ef3b0770e9bcaaed0e298e7af26a3aae9c3a77c593  r4/bossac.exe
963219f37587a7a2a6cf23779d055707a253e7bf0fe6cc3137becc40c98384b2  firmware/blink_r4_minima.bin
22bdf4c1e5a2068fb4299c5d8cdeaa8de88c7d9ce12d5ca7522ff548044d3420  firmware/blink_r4_wifi.bin
95f72b63238b511d85e85ae79b114ef00d5f9414ebbc5622a196d31ee18cdc74  firmware/blink_mega.hex
081bd53f385df747b03bdafe7e154c1f72589f490be8138f3c4cc5517c93253b  firmware/stk500boot_v2_mega2560.hex
```
