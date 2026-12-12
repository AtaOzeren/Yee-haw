<script lang="ts">
  import type { Account } from "./api";
  import AvatarIcon from "./AvatarIcon.svelte";
  import Dialog from "./Dialog.svelte";
  import { focusOnMount } from "./focus";
  import { tintOf } from "./looks";

  interface Props {
    account: Account;
    onconfirm: () => void;
    oncancel: () => void;
  }

  let { account, onconfirm, oncancel }: Props = $props();
</script>

<Dialog>
  <div class="card parchment" role="alertdialog" aria-modal="true" aria-labelledby="ride-title">
    <span class="portrait" style:color={tintOf(account.color)} aria-hidden="true">
      <AvatarIcon icon={account.icon} size={34} />
    </span>
    <h2 id="ride-title" class="display">Ride as {account.name}?</h2>
    <p>Claude Desktop restarts as {account.name}, and Claude Code switches with it.</p>
    <div class="row">
      <button class="stamp-button quiet" onclick={oncancel}>Stay</button>
      <button class="stamp-button" onclick={onconfirm} use:focusOnMount>Ride</button>
    </div>
  </div>
</Dialog>

<style>
  .card {
    width: 250px;
    padding: 18px 16px 16px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 9px;
    text-align: center;
  }

  .portrait {
    width: 48px;
    height: 48px;
    display: grid;
    place-items: center;
    box-shadow:
      inset 0 0 0 1.5px rgba(107, 62, 38, 0.6),
      inset 0 0 0 4px rgba(244, 233, 216, 0.6),
      inset 0 0 0 5px rgba(107, 62, 38, 0.35);
  }

  h2 {
    margin: 0;
    font-size: 18px;
    color: var(--brick);
  }

  p {
    margin: 0;
    font-size: 12px;
  }

  .row {
    display: flex;
    gap: 8px;
    margin-top: 2px;
  }
</style>
