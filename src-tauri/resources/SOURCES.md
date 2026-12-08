# Bundled third-party files

| File | Source | Licence |
|---|---|---|
| avrdude/avrdude.exe, avrdude.conf | avrdude v8.3, windows-x64 release, https://github.com/avrdudes/avrdude/releases/tag/v8.3 (source: same page) | GPL-2.0-or-later (COPYING.txt) |
| firmware/optiboot_atmega328.hex | Optiboot, from the Arduino AVR core 1.8.x bootloaders folder | GPL-2.0-or-later |
| firmware/optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex | MiniCore 3.1.3 (MCUdude), https://github.com/MCUdude/MiniCore | LGPL-2.1 / Optiboot GPL |
| firmware/arduinoisp_uno.hex | ArduinoISP example sketch compiled for Uno (Arduino AVR core 1.8.x) | LGPL-2.1 |
| firmware/blink_uno_{100,1000,5000}.hex | Blink sketch (LED on/off for 100, 1000 or 5000 ms) compiled for Uno (Arduino AVR core 1.8.x) | LGPL-2.1 |
| firmware/blink_atmega8_{100,1000,5000}.hex | Same Blink sketch compiled with MiniCore 3.1.3 for ATmega8, 16 MHz external, no bootloader, LTO disabled | LGPL-2.1 |
| firmware/stk500boot_v2_mega2560.hex | STK500v2 bootloader for the Mega 2560, Arduino AVR core 1.8.x | GPL-2.0-or-later |
| firmware/blink_mega_{100,1000,5000}.hex | Same Blink sketch compiled for Mega 2560 (Arduino AVR core 1.8.x) | LGPL-2.1 |
| firmware/blink_r4_minima_{100,1000,5000}.bin, blink_r4_wifi_{100,1000,5000}.bin | Same Blink sketch compiled with the Arduino UNO R4 core (renesas_uno 1.6.0) | LGPL-2.1 |
| r4/dfu-util.exe | dfu-util 0.11-arduino4 (Arduino build), http://dfu-util.sourceforge.net | GPL-2.0-or-later (COPYING-GPL-2.0.txt) |
| r4/bossac.exe | BOSSA 1.9.1 (Arduino build), https://github.com/shumatech/BOSSA | BSD-3-Clause (BOSSA-LICENSE.txt) |

SHA-256 of the files at the time of bundling:

```
525533521be9bb77ee92dfd86fb49fe4ffdce05196ddcb4e8506fe49754f35c8  avrdude/avrdude.exe
e75250cffc416f0b6be6bb8491a0f075f45ec7c6673a56a60a15d63586f164ec  avrdude/avrdude.conf
3fe5f1e25110ba20ca8ec7b520c1146417bcf864c80ebd960edeb16efa5b9a61  firmware/optiboot_atmega328.hex
8c9cf5a88e13f62223044417a26fe24c6d187f7aa56d4b3dc7f35dbb4a0f6656  firmware/optiboot_flash_atmega8_UART0_115200_16000000L_B5.hex
cbba617412b45e4c81853d7e47526411b52345185ed2456772b80797d5ed7a8d  firmware/arduinoisp_uno.hex
b37f56750291cee4baa33c5d03426160d03a67d622561905adcc4247e2c1a01f  r4/dfu-util.exe
4efa0e974ac7f5f218f118ef3b0770e9bcaaed0e298e7af26a3aae9c3a77c593  r4/bossac.exe
081bd53f385df747b03bdafe7e154c1f72589f490be8138f3c4cc5517c93253b  firmware/stk500boot_v2_mega2560.hex
d71823898f0df4d2a3ebfd6727f5cc8841231061adf834c9bb312a3d36a4f33b  firmware/blink_atmega8_100.hex
2b9330b90e3c75c7a2335c9614babb6b3f09375e069fdfa3b8a9d0eef181e406  firmware/blink_atmega8_1000.hex
49db9bdf0a5632a5a83db26827920a636887fb4d846b9651d8790c743f566a04  firmware/blink_atmega8_5000.hex
bd1502b5dd5359af222707b3a8f9b0eda3252a57a7a5c444322d14a0317c6026  firmware/blink_mega_100.hex
95f72b63238b511d85e85ae79b114ef00d5f9414ebbc5622a196d31ee18cdc74  firmware/blink_mega_1000.hex
2b89e2c54682b10992bcee58fa9b90a1e3ecf117551f56fb3f80e4387d9f8141  firmware/blink_mega_5000.hex
0e77fcc1720b1b3e59b5ffb85a8341798a4128d67cf21a097343d194491d0469  firmware/blink_r4_minima_100.bin
963219f37587a7a2a6cf23779d055707a253e7bf0fe6cc3137becc40c98384b2  firmware/blink_r4_minima_1000.bin
8e8168fcbed5cc9a20065af3dca207d9f013234d49ec8d5a6513a65ce48ebd51  firmware/blink_r4_minima_5000.bin
238c870fd78d70db1801189fd5a98924c5c7febdb123139a5e8b58b1ecc67106  firmware/blink_r4_wifi_100.bin
81738dcc792705d7e37bcdd2c54d227f1ed77d37f5ffedfc0ea9a5dfc1550aa9  firmware/blink_r4_wifi_1000.bin
1a40c88bd395e818c67c561576393005e81585dbd74dae43e7b97f4bd8be27ac  firmware/blink_r4_wifi_5000.bin
678ccbab899fcd680fcfd3e5f89e9aaef8941261a4e2a3fc39d12403ad5299c9  firmware/blink_uno_100.hex
b0486f73bf131e0d2b2cc49db0591a8cf96aa885c3ea7405a7d58d61fe86c7d0  firmware/blink_uno_1000.hex
5e8a8ef15d946a98d4e1ff0b26d96035cc8247fb2ddc0a77609065d57204c453  firmware/blink_uno_5000.hex
```
