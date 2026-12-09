// The sketch a new editor window starts with (also used by New).
export const DEFAULT_SKETCH = `/*
  Blink
  Turns the LED on the board on for one second, then off for one second, repeatedly.
*/

// setup runs once when you press reset or power the board
void setup() {
  // initialize the LED pin as an output.
  pinMode(LED_BUILTIN, OUTPUT);
}

// loop runs over and over again forever
void loop() {
  digitalWrite(LED_BUILTIN, HIGH);  // turn the LED on (HIGH is the voltage level)
  delay(1000);                      // wait for a second
  digitalWrite(LED_BUILTIN, LOW);   // turn the LED off by making the voltage LOW
  delay(1000);                      // wait for a second
}
`;
