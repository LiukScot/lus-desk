import type { Placed } from './api';

/** Both layouts go to the stylesheet, which picks one by the screen's width. */
export function place({ desktop: d, phone: p }: Placed): string {
  return `--dx:${d.x};--dy:${d.y};--dw:${d.w};--dh:${d.h};--px:${p.x};--py:${p.y};--pw:${p.w};--ph:${p.h}`;
}
