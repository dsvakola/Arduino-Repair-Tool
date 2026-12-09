// The sketch a new editor window starts with (also used by New): Vidyasagar Academy's
// LED_BUILTIN Blink code, which blinks at 100 ms so a fresh upload is easy to see.
export const DEFAULT_SKETCH = `/*
  Vidyasagar Academy's LED_BUILTIN Blink Code
  Website: www.vsa.edu.in, Email: softinquiry@vsa.edu.in 
  This program flashes the LED at a rate of 1 sec
  **** Note: If your board's LED_BUILTIN is faulty,
  ********** then connect one external LED between pin-13
  ********** ground next to it through a 220 ohm resistor
  ********** and then upload the code
*/
#define LED 13 // This line is same as: const int LED = 13;
               // or int LED = 13;

void setup() {
  pinMode(LED, OUTPUT);
}

void loop() {
  digitalWrite(LED, HIGH); // LED is ON
  delay(100); // delay of 100ms
  digitalWrite(LED, LOW); // LED is OF
  delay(100); // delay of 100ms
} // program ends here
`.replace(/\r\n/g, "\n"); // same text whatever line endings the checkout uses
