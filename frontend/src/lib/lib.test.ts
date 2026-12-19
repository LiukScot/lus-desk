import { describe, expect, it } from 'vitest';

import { indexAt, path, range } from './chart';
import { figure, speed } from './format';
import { label, t } from './i18n';
import { add, SAMPLES } from './live.svelte';

describe('format', () => {
  it('writes sizes and speeds with the unit that keeps them short', () => {
    expect(speed(0, 'bytes')).toBe('0 B/s');
    expect(speed(999, 'bytes')).toBe('999 B/s');
    expect(speed(1500, 'bytes')).toBe('1.5 kB/s');
    expect(speed(1500, 'bits')).toBe('12 kbit/s');
    expect(figure({ label: 'storage', value: 154053812224, format: 'bytes' })).toBe('154 GB');
    expect(figure({ label: 'download', value: 32311704, format: 'bit-rate' })).toBe('32.3 Mbit/s');
  });

  it('writes the other figures', () => {
    expect(figure({ label: 'cpu', value: 2.05, format: 'percent' })).toBe('2.1%');
    expect(figure({ label: 'disk', value: 79.45, format: 'percent' })).toBe('79%');
    expect(figure({ label: 'ping', value: 71.871, format: 'milliseconds' })).toBe('72 ms');
    expect(figure({ label: 'files', value: 172954, format: 'number' })).toBe('172,954');
    expect(figure({ label: 'status', value: 'paused', format: 'text' })).toBe('paused');
    expect(figure({ label: 'people-home', value: '1 / 1', format: 'text' })).toBe('1 / 1');
    expect(figure({ label: 'x', value: null, format: 'number' })).toBe('–');
  });
});

describe('i18n', () => {
  it('translates the labels it knows and fills in the detail', () => {
    expect(label('free-space')).toBe('Free');
    expect(label('In coda')).toBe('In coda');
    expect(t('missing-key', 'IMMICH_KEY')).toContain('IMMICH_KEY');
  });
});

describe('chart', () => {
  it('leaves room around a steady line', () => {
    expect(range([[50, 50, null]], false, 20)).toEqual([40, 60]);
    expect(range([[30, 80]], false, 20)).toEqual([30, 80]);
    expect(range([[5]], true, 100)).toEqual([0, 100]);
    expect(range([[null], []], false, 20)).toEqual([0, 20]);
  });

  it('puts the newest value at the right and breaks the line at a gap', () => {
    expect(path([0, null, 10, 5], [0, 10], 5, false)).toBe('M25,100M75,0L100,50');
    expect(path([10, 5], [0, 10], 2, true)).toBe('M0,0L100,50L100,100L0,100Z');
    expect(path([], [0, 10], 5, true)).toBe('');
  });

  it('finds the sample under the pointer', () => {
    expect(indexAt(1, 3, 5)).toBe(2);
    expect(indexAt(0.5, 3, 5)).toBe(0);
    expect(indexAt(0, 3, 5)).toBeNull();
  });
});

describe('history', () => {
  it('adds a sample, with a gap for what it lacks', () => {
    const history = add({ times: [1], series: { a: [1] } }, { time: 2, values: { b: 2 } });
    expect(history).toEqual({ times: [1, 2], series: { a: [1, null], b: [null, 2] } });
    expect(add(history, { time: 2, values: { b: 3 } })).toBe(history);
  });

  it('keeps one hour', () => {
    const full = { times: [...Array(SAMPLES).keys()], series: { a: [...Array(SAMPLES).keys()] } };
    const { times, series } = add(full, { time: SAMPLES, values: { a: SAMPLES } });
    expect([times.length, times[0], series.a![0], series.a!.at(-1)]).toEqual([SAMPLES, 1, 1, SAMPLES]);
  });
});
