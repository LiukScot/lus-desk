<script lang="ts">
  const PATHS = {
    pencil: 'M4 20h4L19 9l-4-4L4 16zM13 7l4 4',
    plus: 'M12 5v14M5 12h14',
    close: 'M6 6l12 12M18 6L6 18',
    trash: 'M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13',
    size: 'M14 20h6v-6M20 20l-7-7M10 4H4v6M4 4l7 7',
    history: 'M4 12a8 8 0 108-8 8 8 0 00-7 4M4 4v5h5M12 8v4l3 2',
    grip: 'M9 6h.01M15 6h.01M9 12h.01M15 12h.01M9 18h.01M15 18h.01'
  };
  let { name }: { name: keyof typeof PATHS } = $props();
</script>

<svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path d={PATHS[name]} /></svg>
