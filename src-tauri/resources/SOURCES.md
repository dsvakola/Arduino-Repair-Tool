# Bundled third-party files

| File | Source | Licence |
|---|---|---|
| avrdude/avrdude.exe, avrdude.conf | avrdude v8.3, windows-x64 release, https://github.com/avrdudes/avrdude/releases/tag/v8.3 (source: same page) | GPL-2.0-or-later (COPYING.txt) |
| firmware/optiboot_atmega328.hex | Optiboot, from the Arduino AVR core 1.8.x bootloaders folder | GPL-2.0-or-later |
| firmware/optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex | MiniCore 3.1.3 (MCUdude), https://github.com/MCUdude/MiniCore | LGPL-2.1 / Optiboot GPL |
| firmware/arduinoisp_uno.hex | ArduinoISP example sketch compiled for Uno (Arduino AVR core 1.8.x) | LGPL-2.1 |
| firmware/blink_uno.hex | Blink example sketch compiled for Uno (Arduino AVR core 1.8.x) | LGPL-2.1 |
| firmware/blink_atmega8.hex | Blink example compiled with MiniCore 3.1.3 for ATmega8, 16 MHz external, no bootloader | LGPL-2.1 |

SHA-256 of the files at the time of bundling:

```
525533521be9bb77ee92dfd86fb49fe4ffdce05196ddcb4e8506fe49754f35c8  avrdude/avrdude.exe
e75250cffc416f0b6be6bb8491a0f075f45ec7c6673a56a60a15d63586f164ec  avrdude/avrdude.conf
3fe5f1e25110ba20ca8ec7b520c1146417bcf864c80ebd960edeb16efa5b9a61  firmware/optiboot_atmega328.hex
8c9cf5a88e13f62223044417a26fe24c6d187f7aa56d4b3dc7f35dbb4a0f6656  firmware/optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex
cbba617412b45e4c81853d7e47526411b52345185ed2456772b80797d5ed7a8d  firmware/arduinoisp_uno.hex
b0486f73bf131e0d2b2cc49db0591a8cf96aa885c3ea7405a7d58d61fe86c7d0  firmware/blink_uno.hex
2b9330b90e3c75c7a2335c9614babb6b3f09375e069fdfa3b8a9d0eef181e406  firmware/blink_atmega8.hex
```
