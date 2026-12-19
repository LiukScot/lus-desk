<script lang="ts">
  import type { History } from '../lib/api';
  import { degrees } from '../lib/format';
  import Chart from './Chart.svelte';

  let { sensors, history }: { sensors: string[]; history: History } = $props();

  const lines = $derived(
    sensors.map((sensor) => ({ label: sensor, values: history.series[`temperature:${sensor}`] ?? [] }))
  );
</script>

<Chart {lines} times={history.times} format={degrees} least={20} />
