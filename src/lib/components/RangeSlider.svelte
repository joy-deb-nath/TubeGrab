<script lang="ts">
  let {
    max,
    start = $bindable(0),
    end = $bindable(0),
    step = 1,
  }: { max: number; start: number; end: number; step?: number } = $props();

  let a = $derived(max ? (start / max) * 100 : 0);
  let b = $derived(max ? (end / max) * 100 : 100);

  function onStart(e: Event) {
    const v = +(e.target as HTMLInputElement).value;
    start = Math.min(v, end - step);
    (e.target as HTMLInputElement).value = String(start);
  }
  function onEnd(e: Event) {
    const v = +(e.target as HTMLInputElement).value;
    end = Math.max(v, start + step);
    (e.target as HTMLInputElement).value = String(end);
  }
</script>

<div class="rs" style="--a:{a}%; --b:{b}%">
  <div class="track"><div class="fill"></div></div>
  <input type="range" min="0" {max} {step} value={start} oninput={onStart} aria-label="Clip start" />
  <input type="range" min="0" {max} {step} value={end} oninput={onEnd} aria-label="Clip end" />
</div>

<style>
  .rs {
    position: relative;
    height: 28px;
  }
  .track {
    position: absolute;
    left: 0;
    right: 0;
    top: 50%;
    height: 6px;
    margin-top: -3px;
    border-radius: 99px;
    background: var(--surface-3);
  }
  .fill {
    position: absolute;
    top: 0;
    bottom: 0;
    left: var(--a);
    right: calc(100% - var(--b));
    border-radius: 99px;
    background: linear-gradient(90deg, var(--accent), var(--accent-2));
  }
  input {
    position: absolute;
    inset: 0;
    width: 100%;
    margin: 0;
    background: none;
    pointer-events: none;
    appearance: none;
    -webkit-appearance: none;
  }
  input::-webkit-slider-runnable-track {
    background: none;
    height: 28px;
  }
  input::-webkit-slider-thumb {
    -webkit-appearance: none;
    pointer-events: auto;
    width: 18px;
    height: 18px;
    margin-top: 5px;
    border-radius: 50%;
    background: #fff;
    border: 0;
    box-shadow:
      0 0 0 4px color-mix(in srgb, var(--accent) 35%, transparent),
      0 2px 6px rgba(0, 0, 0, 0.35);
    cursor: grab;
    transition: box-shadow 0.15s;
  }
  input::-webkit-slider-thumb:active {
    cursor: grabbing;
    box-shadow:
      0 0 0 6px color-mix(in srgb, var(--accent) 45%, transparent),
      0 2px 6px rgba(0, 0, 0, 0.35);
  }
  input:focus-visible::-webkit-slider-thumb {
    box-shadow:
      0 0 0 6px color-mix(in srgb, var(--accent) 55%, transparent),
      0 2px 6px rgba(0, 0, 0, 0.35);
  }
</style>
