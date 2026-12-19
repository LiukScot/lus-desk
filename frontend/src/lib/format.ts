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

export const time = (milliseconds: number) =>
  new Intl.DateTimeFormat(locale, { timeStyle: 'short' }).format(milliseconds);

export function figure({ label: name, value, format }: Figure): string {
  if (value === null || value === undefined) return '–';
  if (typeof value !== 'number') {
    return name === 'status' ? label(`status-${value}`) : String(value);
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
    default:
      return digits(value, 1);
  }
}
