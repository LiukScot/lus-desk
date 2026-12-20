import type { Figure, NetworkUnit } from './api';
import { label, locale } from './i18n';

const PREFIXES = ['', 'k', 'M', 'G', 'T', 'P'];

function scaled(value: number, unit: string): string {
  const size = Math.abs(value);
  const step = size < 1000 ? 0 : Math.min(Math.floor(Math.log10(size) / 3), PREFIXES.length - 1);
  const amount = value / 1000 ** step;
  return `${digits(amount, step > 0 && Math.abs(amount) < 100 ? 1 : 0)} ${PREFIXES[step]}${unit}`;
}

const digits = (value: number, maximumFractionDigits: number) =>
  new Intl.NumberFormat(locale, { maximumFractionDigits }).format(value);

export const speed = (bytes: number, unit: NetworkUnit) =>
  unit === 'bits' ? scaled(bytes * 8, 'bit/s') : scaled(bytes, 'B/s');

export const degrees = (value: number) => `${digits(value, 0)} °C`;

const unit = (value: number, unit: 'day' | 'hour' | 'minute') =>
  new Intl.NumberFormat(locale, { style: 'unit', unit, unitDisplay: 'narrow' }).format(value);

/** The two largest units: days and hours, or hours and minutes. */
export function duration(seconds: number): string {
  const days = Math.floor(seconds / 86400);
  const hours = Math.floor(seconds / 3600) % 24;
  const minutes = Math.floor(seconds / 60) % 60;
  if (days > 0) return `${unit(days, 'day')} ${unit(hours, 'hour')}`;
  return hours > 0 ? `${unit(hours, 'hour')} ${unit(minutes, 'minute')}` : unit(minutes, 'minute');
}

export const time = (milliseconds: number) =>
  new Intl.DateTimeFormat(locale, { timeStyle: 'short' }).format(milliseconds);

export function figure({ label: name, value, format }: Figure): string {
  if (value === null || value === undefined) return '–';
  if (typeof value !== 'number') {
    const named = ['status', 'backup', 'check'].includes(name);
    return named ? label(`${name}-${value}`) : String(value);
  }
  switch (format) {
    case 'percent':
      return `${digits(value, value < 10 ? 1 : 0)}%`;
    case 'bytes':
      return scaled(value, 'B');
    case 'byte-rate':
      return scaled(value, 'B/s');
    case 'bit-rate':
      return scaled(value, 'bit/s');
    case 'milliseconds':
      return `${digits(value, 0)} ms`;
    case 'celsius':
      return degrees(value);
    case 'seconds':
      return duration(value);
    default:
      return digits(value, 1);
  }
}

/** The figures a block shows, in order: the chosen ones the service still
 * gives, or the usual ones when there is no choice or the service gives none of
 * it. */
export function shown(figures: Figure[], chosen?: string[]): Figure[] {
  const byLabel = new Map(figures.map((item) => [item.label, item]));
  const picked = chosen?.flatMap((name) => byLabel.get(name) ?? []) ?? [];
  // A service that stopped giving the chosen ones still shows the usual ones.
  return picked.length ? picked : figures.filter(({ extra }) => !extra);
}

/** Every figure, the shown ones first: the rows of the choice. */
export function ordered(figures: Figure[], chosen?: string[]): Figure[] {
  const first = shown(figures, chosen);
  return [...first, ...figures.filter((item) => !first.includes(item))];
}
