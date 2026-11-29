<script lang="ts">
  import { fly } from "svelte/transition";
  import Icon from "../Icon.svelte";
  import { toasts, dismissToast } from "../state.svelte";
</script>

<div class="toasts" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="toast {t.kind}" transition:fly={{ y: 16, duration: 180 }}>
      <span class="ico">
        <Icon name={t.kind === "error" ? "alert" : t.kind === "success" ? "check" : "sparkle"} size={15} stroke={2.4} />
      </span>
      <span class="msg">{t.message}</span>
      {#if t.action}
        <button
          class="act"
          onclick={() => {
            t.action?.run();
            dismissToast(t.id);
          }}>{t.action.label}</button>
      {/if}
      <button class="close" aria-label="Dismiss" onclick={() => dismissToast(t.id)}><Icon name="x" size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    right: 20px;
    bottom: 20px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 100;
    pointer-events: none;
    max-width: min(420px, calc(100vw - 40px));
  }
  .toast {
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 10px 10px 12px;
    border-radius: 12px;
    background: var(--surface-elev);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
    font-size: 13px;
  }
  .ico {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    flex: none;
    background: var(--surface-3);
    color: var(--text-2);
  }
  .success .ico {
    background: color-mix(in srgb, var(--success) 18%, transparent);
    color: var(--success);
  }
  .error .ico {
    background: color-mix(in srgb, var(--danger) 18%, transparent);
    color: var(--danger);
  }
  .msg {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .act {
    font-weight: 600;
    color: var(--accent);
    padding: 4px 8px;
    border-radius: 6px;
  }
  .act:hover {
    background: var(--accent-soft);
  }
  .close {
    color: var(--text-3);
    padding: 4px;
    border-radius: 6px;
    display: grid;
  }
  .close:hover {
    background: var(--surface-3);
    color: var(--text);
  }
</style>
