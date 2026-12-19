export type Values = (number | null)[];

/** The lowest and highest value drawn, with room so a steady line is not a cliff. */
export function range(lines: Values[], fromZero: boolean, least: number): [number, number] {
  let low = Infinity;
  let high = -Infinity;
  for (const line of lines) {
    for (const value of line) {
      if (value === null) continue;
      low = Math.min(low, value);
      high = Math.max(high, value);
    }
  }
  if (low > high) return [0, least];
  if (fromZero) return [0, Math.max(high, least)];
  const missing = Math.max(0, least - (high - low)) / 2;
  return [low - missing, high + missing];
}

/**
 * The line in a square of 100 by 100, the newest value at the right edge. Each
 * stretch without gaps is a path of its own.
 */
export function path(values: Values, [low, high]: [number, number], slots: number, filled: boolean): string {
  const x = (index: number) => round(100 - ((values.length - 1 - index) / (slots - 1)) * 100);
  const y = (value: number) => round(100 - ((value - low) / (high - low)) * 100);
  let result = '';
  let start: number | null = null;
  for (let index = 0; index <= values.length; index++) {
    const value = values[index] ?? null;
    if (value !== null) {
      result += `${start === null ? 'M' : 'L'}${x(index)},${y(value)}`;
      start ??= index;
    } else if (start !== null) {
      if (filled) result += `L${x(index - 1)},100L${x(start)},100Z`;
      start = null;
    }
  }
  return result;
}

const round = (value: number) => Math.round(value * 100) / 100;

/** The value under a point `at` of the width, from 0 to 1. */
export function indexAt(at: number, length: number, slots: number): number | null {
  const index = length - 1 - Math.round((1 - at) * (slots - 1));
  return index >= 0 && index < length ? index : null;
}
