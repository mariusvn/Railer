/* Front of a French signal with its lit lamps, shared by the mockups. Only discs and rounded rectangles, as in egui.
   Places of the lamps, one step apart. A: block signal. C: protected stop. H: the same with reduced speeds. V: sidings. */
const signalTargets = {
  A: { plates: [[0, 0, 0, 2]], lamps: { green: [0, 0], red_1: [0, 1], yellow_1: [0, 2] } },
  C: { plates: [[0, 0, 0, 4]], lamps: { red_2: [0, 0], white: [0, 1], green: [0, 2], red_1: [0, 3], yellow_1: [0, 4] }, eyelet: [-1.25, 4.6] },
  H: { plates: [[0, 0, 0, 5], [0, 0, 1.3, 0], [1.3, -1.2, 1.3, 1.2]], eyelet: [-1.25, 5.6],
    lamps: { slow_1: [0, 0], slow_2: [1.3, 0], reminder_1: [1.3, -1.2], reminder_2: [1.3, 1.2], red_2: [0, 1], white: [0, 2], green: [0, 3], red_1: [0, 4], yellow_1: [0, 5] } },
  V: { plates: [[0, 0, 0, 1]], lamps: { violet: [0, 0], white: [0, 1] } },
};
const lampColour = name => ({ green: "#3ddc84", red: "#ff4b3e", yellow: "#ffc533", slow: "#ffc533", reminder: "#ffc533", white: "#f4f6ff", violet: "#a573ff", eyelet: "#f4f6ff" })[name.split("_")[0]];

/* `lit` names the lamps, with a star after those that flash. `step` is the distance between two lamps, in pixels. */
function signalTarget(type, lit, step = 17) {
  const { plates, lamps, eyelet } = signalTargets[type], reach = 0.75;
  const xs = plates.flatMap(([left, , right]) => [left - reach, right + reach]), ys = plates.flatMap(([, top, , bottom]) => [top - reach, bottom + reach]);
  if (eyelet) { xs.push(eyelet[0] - 0.5); ys.push(eyelet[1] + 0.5); }
  const left = Math.min(...xs) * step - 1, top = Math.min(...ys) * step - 1, width = Math.max(...xs) * step + 1 - left, height = Math.max(...ys) * step + 1 - top;
  const plate = (size, colour) => plates.map(([x, y, right, bottom]) => `<rect x="${(x - size) * step}" y="${(y - size) * step}" width="${(right - x + 2 * size) * step}" height="${(bottom - y + 2 * size) * step}" rx="${size * step}" fill="${colour}"/>`).join("");
  const lamp = (name, [x, y], radius) => {
    const isFlashing = lit.includes(`${name}*`), isLit = isFlashing || lit.includes(name);
    return `<circle cx="${x * step}" cy="${y * step}" r="${radius * step}" fill="${isLit ? lampColour(name) : "#2b3235"}" ${isFlashing ? 'class="flashing"' : ""}/>`;
  };
  const eyeletPlate = eyelet ? `<rect x="${(eyelet[0] - 0.45) * step}" y="${(eyelet[1] - 0.45) * step}" width="${0.9 * step}" height="${0.9 * step}" fill="#0b0d0e" stroke="#c9cfcc"/>${lamp("eyelet", eyelet, 0.2)}` : "";
  return `<svg viewBox="${left} ${top} ${width} ${height}" width="${width.toFixed(1)}" height="${height.toFixed(1)}" aria-hidden="true">${plate(reach, "#c9cfcc")}${plate(reach - 0.09, "#0b0d0e")}${Object.entries(lamps).map(([name, place]) => lamp(name, place, 0.34)).join("")}${eyeletPlate}</svg>`;
}
