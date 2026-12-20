import 'svelte/elements';

declare module 'svelte/elements' {
  // The attributes gridstack reads: gs-id, gs-x, gs-min-w and so on.
  export interface HTMLAttributes<T> {
    [attribute: `gs-${string}`]: string | number | undefined;
  }
}
