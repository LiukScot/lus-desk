/** What the server answers; `server/src/desk.rs` describes the fields. */

export interface Area {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Placed {
  id: string;
  name: string;
  desktop: Area;
  phone: Area;
}

export type Widget =
  | { type: 'temperature'; sensors: string[] }
  | { type: 'network'; interface: string; unit: NetworkUnit }
  | { type: 'service' };

export type NetworkUnit = 'bytes' | 'bits';

export interface Block extends Placed {
  link?: string;
  icon?: string;
  icon_light?: string;
  container: boolean;
  widget?: Widget;
}

export interface Group extends Placed {
  blocks: Block[];
}

export interface Page {
  id: string;
  name: string;
  groups: Group[];
}

export interface Desk {
  pages: Page[];
}

export type Format = 'number' | 'percent' | 'bytes' | 'byte-rate' | 'bit-rate' | 'milliseconds' | 'text';

export interface Figure {
  label: string;
  value: unknown;
  format: Format;
}

export type Reading =
  | { figures: Figure[] }
  | { problem: 'missing-key' | 'refused' | 'unreachable' | 'unexpected'; detail?: string };

export type ContainerState = 'running' | 'starting' | 'unhealthy' | 'stopped' | 'missing' | 'unknown';

export interface State {
  readings: Record<string, Reading>;
  containers: Record<string, ContainerState>;
}

export interface Sample {
  time: number;
  values: Record<string, number>;
}

export interface History {
  times: number[];
  series: Record<string, (number | null)[]>;
}

async function get<T>(path: string): Promise<T> {
  const response = await fetch(path);
  if (!response.ok) throw new Error(`${path}: ${response.status}`);
  return response.json() as Promise<T>;
}

export const getDesk = () => get<Desk>('/api/desk');
export const getHistory = () => get<History>('/api/history');
