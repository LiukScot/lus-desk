/** The pause in the typing after which a field is saved. */
export const TYPING = 800;

/** Runs `run` once, `wait` milliseconds after the last `schedule`. `flush` runs
 * a waiting one at once, and does nothing when none waits. */
export function later(run: () => void, wait: number) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const fire = () => {
    clearTimeout(timer);
    timer = undefined;
    run();
  };
  return {
    schedule() {
      clearTimeout(timer);
      timer = setTimeout(fire, wait);
    },
    flush() {
      if (timer !== undefined) fire();
    }
  };
}
