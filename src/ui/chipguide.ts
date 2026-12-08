/** Step-by-step guide for replacing the removable (DIP) ATmega328P of an Uno R3. */
const STEPS = [
  "Unplug the faulty board from USB and remove every wire. Touch a grounded metal object first to discharge static.",
  "Look at the old chip before removing it: the half-moon notch at one end points to the edge of the board away from the USB socket and the power jack. The new chip must face the same way.",
  "Lever the chip out gently: slide a small flat screwdriver under one end and lift a little, then do the same at the other end. Repeat until it comes free. Never lift one end only, or the legs bend.",
  "Use an ATmega328P-PU (28-pin DIP). An ATmega328-PU (without P) also works. Some chips sold as \"328P\" are really ATmega8: the tool recognises them and explains what to do.",
  "If the legs of the new chip splay outwards, rest one row of legs flat on the table and tilt the chip gently until the legs point straight down. Do the same for the other row.",
  "Line up all 28 legs with the socket, notch the same way as the old chip, and press down evenly with your thumb. Check that no leg is folded under the chip or outside the socket.",
  "Wire the boards again as shown in step 3, plug the repaired board into its own USB cable and press \"Test again\". A new chip has no bootloader yet: the next step burns it.",
];

export function chipReplacementGuide(): HTMLElement {
  const box = document.createElement("details");
  box.className = "card guide";
  box.open = true;
  const sum = document.createElement("summary");
  sum.textContent = "How to replace the chip (Uno R3)";
  const ol = document.createElement("ol");
  for (const s of STEPS) {
    const li = document.createElement("li");
    li.textContent = s;
    ol.append(li);
  }
  box.append(sum, ol);
  box.dataset.status = "Chip replacement guide for the Uno R3.";
  return box;
}
