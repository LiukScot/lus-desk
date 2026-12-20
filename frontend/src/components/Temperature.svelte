<script lang="ts">
  import type { History } from '../lib/api';
  import { degrees } from '../lib/format';
  import { sensor } from '../lib/i18n';
  import Chart from './Chart.svelte';

  let { sensors, history }: { sensors: string[]; history: History } = $props();

  const lines = $derived(
    sensors.map((name) => ({ label: sensor(name), values: history.series[`temperature:${name}`] ?? [] }))
  );
</script>

<Chart {lines} times={history.times} format={degrees} least={20} />
