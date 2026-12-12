<script lang="ts">
  import { COLORS, ICONS, type Account, type ColorName, type IconName } from "./api";
  import AvatarIcon from "./AvatarIcon.svelte";
  import { selectOnMount } from "./focus";
  import { tintOf } from "./looks";

  interface Props {
    account: Account;
    /** The name and look being chosen; they start as the account's own. */
    name: string;
    icon: IconName;
    color: ColorName;
    onsave: () => void;
    oncancel: () => void;
  }

  let {
    account,
    name = $bindable(),
    icon = $bindable(),
    color = $bindable(),
    onsave,
    oncancel,
  }: Props = $props();

  function submit(event: SubmitEvent): void {
    event.preventDefault();
    if (name.trim()) onsave();
  }

  const ICON_LABELS: Record<IconName, string> = {
    hat: "Hat",
    boot: "Boot",
    cactus: "Cactus",
    horseshoe: "Horseshoe",
    "wagon-wheel": "Wagon wheel",
  };
</script>

<div class="veil">
  <div class="card parchment" role="dialog" aria-modal="true" aria-labelledby="edit-title">
    <form onsubmit={submit}>
      <h2 id="edit-title" class="display">Edit {account.name}</h2>
      <div class="preview" style:color={tintOf(color)}>
        <AvatarIcon {icon} size={56} />
      </div>
      <label class="name">
        <span class="typewriter">Name</span>
        <input type="text" maxlength="32" bind:value={name} use:selectOnMount />
      </label>
      <div class="choices" role="radiogroup" aria-label="Icon">
        {#each ICONS as option (option)}
          <button
            type="button"
            class="icon-choice"
            role="radio"
            aria-checked={icon === option}
            aria-label={ICON_LABELS[option]}
            title={ICON_LABELS[option]}
            style:color={tintOf(color)}
            onclick={() => (icon = option)}
          >
            <AvatarIcon icon={option} size={26} />
          </button>
        {/each}
      </div>
      <div class="choices" role="radiogroup" aria-label="Color">
        {#each COLORS as option (option)}
          <button
            type="button"
            class="swatch"
            role="radio"
            aria-checked={color === option}
            aria-label={option}
            title={option}
            style:background={tintOf(option)}
            onclick={() => (color = option)}
          ></button>
        {/each}
      </div>
      <div class="row">
        <button type="button" class="stamp-button quiet" onclick={oncancel}>Cancel</button>
        <button type="submit" class="stamp-button" disabled={!name.trim()}>Save</button>
      </div>
    </form>
  </div>
</div>

<style>
  .veil {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: grid;
    place-items: center;
    background: rgba(20, 12, 8, 0.6);
    animation: fade 160ms ease;
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  .card {
    width: 250px;
    padding: 16px 16px 14px;
  }

  form {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }

  h2 {
    margin: 0;
    font-size: 17px;
    color: var(--brick);
  }

  .name {
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 11px;
    color: var(--ink-faded);
  }

  .name input {
    text-align: center;
  }

  .preview {
    width: 74px;
    height: 74px;
    display: grid;
    place-items: center;
    box-shadow:
      inset 0 0 0 1.5px rgba(107, 62, 38, 0.6),
      inset 0 0 0 5px rgba(244, 233, 216, 0.6),
      inset 0 0 0 6px rgba(107, 62, 38, 0.35);
  }

  .choices {
    display: flex;
    gap: 6px;
  }

  .icon-choice {
    width: 38px;
    height: 38px;
    display: grid;
    place-items: center;
    border-radius: 4px;
  }

  .icon-choice:hover,
  .icon-choice[aria-checked="true"] {
    background: rgba(107, 62, 38, 0.14);
  }

  .icon-choice[aria-checked="true"] {
    box-shadow: inset 0 0 0 2px var(--ink-faded);
  }

  .swatch {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 2px rgba(0, 0, 0, 0.15);
  }

  .swatch[aria-checked="true"] {
    box-shadow:
      0 0 0 2px var(--parchment),
      0 0 0 4px var(--ink);
  }

  .row {
    display: flex;
    gap: 8px;
  }
</style>
