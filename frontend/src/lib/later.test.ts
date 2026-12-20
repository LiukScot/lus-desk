import { afterEach, expect, it, vi } from 'vitest';
import { later } from './later';

afterEach(() => vi.useRealTimers());

it('runs once after the last call, or at once when flushed', () => {
  vi.useFakeTimers();
  const run = vi.fn();
  const typing = later(run, 800);
  typing.flush();
  expect(run).not.toHaveBeenCalled();
  typing.schedule();
  vi.advanceTimersByTime(700);
  typing.schedule();
  vi.advanceTimersByTime(700);
  expect(run).not.toHaveBeenCalled();
  vi.advanceTimersByTime(100);
  expect(run).toHaveBeenCalledTimes(1);
  typing.schedule();
  typing.flush();
  vi.advanceTimersByTime(800);
  expect(run).toHaveBeenCalledTimes(2);
});
