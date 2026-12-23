// Finds what differs between two pictures (EV-14).

/** A part of a picture, in shares of its width and height. */
export type Region = { x: number; y: number; width: number; height: number };
type Pixels = { data: Uint8ClampedArray; width: number; height: number };

/** How far apart two colors have to be to count, out of 765. Less is noise from drawing text. */
const FAR = 48;

/**
 * The parts that differ, as few boxes as describe them. Pictures are compared at their own size from
 * the top left, so what only one of them has counts as different.
 */
export function regions(a: Pixels, b: Pixels, cell = 12): Region[] {
  const [width, height] = [Math.max(a.width, b.width), Math.max(a.height, b.height)];
  const [columns, rows] = [Math.ceil(width / cell), Math.ceil(height / cell)];
  const differs = new Uint8Array(columns * rows);
  const at = (p: Pixels, x: number, y: number, c: number): number => (x < p.width && y < p.height ? (p.data[(y * p.width + x) * 4 + c] ?? 0) : -255);
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const i = Math.floor(y / cell) * columns + Math.floor(x / cell);
      if (differs[i]) continue;
      let far = 0;
      for (let c = 0; c < 3; c++) far += Math.abs(at(a, x, y, c) - at(b, x, y, c));
      if (far > FAR) differs[i] = 1;
    }
  // Cells that touch, or nearly, are one part.
  const seen = new Uint8Array(columns * rows);
  const boxes: [x0: number, y0: number, x1: number, y1: number][] = [];
  for (let start = 0; start < differs.length; start++) {
    if (!differs[start] || seen[start]) continue;
    const box: [number, number, number, number] = [columns, rows, 0, 0];
    const queue = [start];
    seen[start] = 1;
    for (let i = queue.pop(); i !== undefined; i = queue.pop()) {
      const [x, y] = [i % columns, Math.floor(i / columns)];
      box[0] = Math.min(box[0], x);
      box[1] = Math.min(box[1], y);
      box[2] = Math.max(box[2], x + 1);
      box[3] = Math.max(box[3], y + 1);
      for (let dy = -2; dy <= 2; dy++)
        for (let dx = -3; dx <= 3; dx++) {
          const [nx, ny] = [x + dx, y + dy];
          const n = ny * columns + nx;
          if (nx < 0 || ny < 0 || nx >= columns || ny >= rows || seen[n] || !differs[n]) continue;
          seen[n] = 1;
          queue.push(n);
        }
    }
    boxes.push(box);
  }
  return boxes.map(([x0, y0, x1, y1]) => ({
    x: (x0 * cell) / width,
    y: (y0 * cell) / height,
    width: Math.min(1, (x1 * cell) / width) - (x0 * cell) / width,
    height: Math.min(1, (y1 * cell) / height) - (y0 * cell) / height,
  }));
}
