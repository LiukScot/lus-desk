import { getHistory, type History, type Sample, type State } from './api';

/** One hour, a sample every five seconds, as the server keeps. */
export const SAMPLES = 720;
const RETRY = 5000;

export function add(history: History, { time, values }: Sample): History {
  const length = history.times.length;
  if (length > 0 && time <= history.times[length - 1]!) return history;
  const keep = -(SAMPLES - 1);
  const series: History['series'] = {};
  for (const name of new Set([...Object.keys(history.series), ...Object.keys(values)])) {
    const old = history.series[name] ?? new Array<null>(length).fill(null);
    series[name] = [...old.slice(keep), values[name] ?? null];
  }
  return { times: [...history.times.slice(keep), time], series };
}

/** Keeps the numbers up to date while the page is in front. */
export class Live {
  state = $state.raw<State>({ revision: '', readings: {}, containers: {} });
  history = $state.raw<History>({ times: [], series: {} });
  offline = $state(false);

  #source: EventSource | undefined;
  #retry: ReturnType<typeof setTimeout> | undefined;

  start(): () => void {
    const follow = () => (document.hidden ? this.#close() : this.#open());
    document.addEventListener('visibilitychange', follow);
    follow();
    return () => {
      document.removeEventListener('visibilitychange', follow);
      this.#close();
    };
  }

  #open() {
    this.#close();
    const source = new EventSource('/api/live');
    this.#source = source;
    source.onopen = async () => {
      this.offline = false;
      try {
        const history = await getHistory();
        if (this.#source === source) this.history = history;
      } catch {
        // The samples that arrive still fill the charts from here on.
      }
    };
    source.onerror = () => {
      this.offline = true;
      // The browser tries again by itself, except after an answer it can't use.
      if (source.readyState === EventSource.CLOSED) {
        this.#retry = setTimeout(() => this.#open(), RETRY);
      }
    };
    source.addEventListener('state', (event) => {
      this.state = JSON.parse(event.data) as State;
    });
    source.addEventListener('sample', (event) => {
      this.history = add(this.history, JSON.parse(event.data) as Sample);
    });
  }

  #close() {
    clearTimeout(this.#retry);
    this.#source?.close();
    this.#source = undefined;
  }
}
