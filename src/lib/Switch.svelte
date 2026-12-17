<script lang="ts">
  /** An on/off switch. `busy` shows a waiting state and ignores clicks. */
  let {
    checked,
    label,
    onchange,
    busy = false,
    disabled = false,
    size = "large",
    tone = "ok",
  }: {
    checked: boolean;
    label: string;
    onchange: (checked: boolean) => void;
    busy?: boolean;
    disabled?: boolean;
    size?: "large" | "medium" | "small";
    tone?: "ok" | "log";
  } = $props();
</script>

<button
  type="button"
  role="switch"
  class="switch {size} {tone}"
  class:on={checked}
  class:busy
  aria-checked={checked}
  aria-busy={busy}
  aria-label={label}
  {disabled}
  onclick={() => !busy && onchange(!checked)}
>
  <span class="knob"></span>
</button>

<style>
  .switch {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: flex-start;
    box-sizing: border-box;
    padding: 2px;
    background: var(--switch-off);
    transition: background-color 0.15s;
  }

  .switch:hover:not(:disabled) {
    background-color: var(--switch-off);
    filter: brightness(0.97);
  }

  .switch.on,
  .switch.on:hover:not(:disabled) {
    justify-content: flex-end;
    background-color: var(--ok);
  }

  .switch.log.on,
  .switch.log.on:hover:not(:disabled) {
    background-color: #3fcf7a;
  }

  .switch.log {
    background-color: #4a505c;
  }

  .large {
    width: 44px;
    height: 26px;
    border-radius: 13px;
  }

  .medium {
    width: 40px;
    height: 24px;
    border-radius: 12px;
  }

  .small {
    width: 30px;
    height: 18px;
    border-radius: 9px;
  }

  .knob {
    display: block;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.3);
  }

  .large .knob {
    width: 22px;
    height: 22px;
  }

  .medium .knob {
    width: 20px;
    height: 20px;
  }

  .small .knob {
    width: 14px;
    height: 14px;
    box-shadow: none;
  }

  /* Waiting: the knob sits in the middle and pulses until the engine settles. */
  .busy,
  .busy:hover:not(:disabled) {
    justify-content: center;
    background-color: var(--amber);
    cursor: progress;
  }

  .busy .knob {
    animation: pulse 1s ease-in-out infinite alternate;
  }

  @keyframes pulse {
    from {
      transform: scale(0.75);
    }
    to {
      transform: scale(1);
    }
  }
</style>
