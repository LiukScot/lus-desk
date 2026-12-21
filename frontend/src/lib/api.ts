import { recall, remember } from './storage';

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
  | { type: 'host'; part: 'backup' | 'raid' | 'updates' | 'fail2ban' | 'clamav' | 'tailscale' }
  /** Any other service: the server keeps its settings. */
  | { type: 'service' };

export type NetworkUnit = 'bytes' | 'bits';

export interface Block extends Placed {
  link?: string;
  icon?: string;
  icon_light?: string;
  container: boolean;
  widget?: Widget;
  /** The labels of the figures shown, in order. Without it the usual ones. */
  figures?: string[];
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
  /** Blocks taken off the pages, whole, to be put back. */
  hidden: Block[];
  /** Changes with the content of the desk. */
  revision: string;
  /** The name of the computer, once Glances has told it. */
  server: string | null;
  editing: 'off' | 'locked' | 'open';
  /** With the gallery: the services the desk has none of. */
  services?: Service[];
}

/** A service a widget reads, and what its form asks. */
export interface Service {
  kind: string;
  name: string;
  icon: string;
  /** The address Lu's Desk reaches it at, when known. */
  url?: string;
  /** The Docker container it runs in. */
  container?: string;
  /** The Docker network Lu's Desk needs to reach that container. */
  network?: string;
  /** Plain settings and their first value. */
  settings: Record<string, string>;
  /** The settings that are keys: the server never gives them back. */
  secrets: string[];
}

/** The service of a block on the desk, as its form shows it. */
export type Connection = Pick<Service, 'kind' | 'settings' | 'secrets'> & { url: string };

export type Format =
  | 'number'
  | 'percent'
  | 'bytes'
  | 'byte-rate'
  | 'bit-rate'
  | 'milliseconds'
  | 'celsius'
  | 'seconds'
  | 'text';

export interface Figure {
  label: string;
  value: unknown;
  format: Format;
  /** Shown only when chosen in the edit mode. */
  extra?: boolean;
  /** Something to look at: a failed backup, a key about to expire. */
  alert?: boolean;
}

export type Reading =
  | { figures: Figure[] }
  | {
      problem: 'missing-key' | 'refused' | 'unreachable' | 'unexpected' | 'no-host' | 'host-late';
      detail?: string;
    };

export type ContainerState = 'running' | 'starting' | 'unhealthy' | 'stopped' | 'missing' | 'unknown';

export interface State {
  revision: string;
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

const SESSION = 'session';
/** Other ports cannot read it, while they would receive a cookie. */
function session(): Record<string, string> {
  const session = recall(SESSION);
  return session ? { 'X-Lus-Desk-Session': session } : {};
}

export class SignedOut extends Error {}

async function get<T>(path: string): Promise<T> {
  const response = await fetch(path, { headers: session() });
  if (response.status === 401) throw new SignedOut(path);
  if (!response.ok) throw new Error(`${path}: ${response.status}`);
  return response.json() as Promise<T>;
}

/** With `gallery`, the widgets the server found wait among the hidden blocks. */
export const getDesk = (gallery = false) => get<Desk>(gallery ? '/api/desk?gallery' : '/api/desk');
export const getHistory = () => get<History>('/api/history');

function send(method: string, path: string, body: object): Promise<Response> {
  const headers = { 'Content-Type': 'application/json', ...session() };
  return fetch(path, { method, headers, body: JSON.stringify(body) });
}

export type LoginProblem = { left: number } | { minutes: number } | { detail: string } | 'failed';

/** Keeps the session. Returns nothing when the password is right. */
export async function login(password: string): Promise<LoginProblem | undefined> {
  try {
    const response = await send('POST', '/api/login', { password });
    if (response.ok) {
      const { session } = (await response.json()) as { session: string };
      remember(SESSION, session);
      return undefined;
    }
    if ([401, 403, 429].includes(response.status)) return (await response.json()) as LoginProblem;
  } catch {
    // The same advice as for an answer that makes no sense.
  }
  return 'failed';
}

export type SaveProblem = 'signed-out' | 'conflict' | 'failed' | { detail: string };

/** Saves the pages over the desk at `revision`. Answers the new revision, which
 * the next save sends. */
export async function saveDesk(
  revision: string,
  pages: Page[],
  hidden: Block[]
): Promise<{ revision: string } | SaveProblem> {
  try {
    const response = await send('PUT', '/api/desk', { revision, pages, hidden });
    if (response.ok) return (await response.json()) as { revision: string };
    if (response.status === 401) return 'signed-out';
    if (response.status === 409) return 'conflict';
    return (await response.json()) as { detail: string };
  } catch {
    return 'failed';
  }
}

/** The service of the block `id`; `undefined` when this block has none to change. */
export async function getConnection(id: string): Promise<Connection | undefined> {
  const response = await fetch(`/api/widget?id=${encodeURIComponent(id)}`, { headers: session() });
  if (response.status === 401) throw new SignedOut(id);
  if (response.status === 404) return undefined;
  if (!response.ok) throw new Error(`/api/widget: ${response.status}`);
  return (await response.json()) as Connection;
}

export interface Connect {
  revision: string;
  /** A block on the desk, or the id of a new one. */
  id: string;
  kind: string;
  url: string;
  settings: Record<string, string>;
  /** Empty for a key that stays as it is. */
  secrets: Record<string, string>;
}

/** Saves a service's address, settings and keys. A new block waits among the
 * hidden ones. */
export async function connect(body: Connect): Promise<{ revision: string; block: Block } | SaveProblem> {
  try {
    const response = await send('PUT', '/api/widget', body);
    if (response.ok) return (await response.json()) as { revision: string; block: Block };
    if (response.status === 401) return 'signed-out';
    if (response.status === 409) return 'conflict';
    return (await response.json()) as { detail: string };
  } catch {
    return 'failed';
  }
}

export interface Proposal {
  name: string | null;
  icon: string | null;
}

export async function propose(link: string): Promise<Proposal> {
  try {
    const response = await send('POST', '/api/bookmark', { link });
    if (response.ok) return (await response.json()) as Proposal;
  } catch {
    // The form asks for the name and the logo.
  }
  return { name: null, icon: null };
}
