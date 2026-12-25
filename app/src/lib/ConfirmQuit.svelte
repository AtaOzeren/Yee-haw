<script lang="ts">
  import AvatarIcon from "./AvatarIcon.svelte";
  import Dialog from "./Dialog.svelte";
  import { focusOnMount } from "./focus";
  import { trayName } from "./platform";

  interface Props {
    onconfirm: () => void;
    oncancel: () => void;
  }

  let { onconfirm, oncancel }: Props = $props();
</script>

<Dialog labelledby="quit-title" role="alertdialog" width={250}>
  <span class="hat" aria-hidden="true"><AvatarIcon icon="hat" size={34} /></span>
  <h2 id="quit-title" class="display">Leaving town?</h2>
  <p>Yee-haw leaves the {trayName}. Your current account stays in the saddle.</p>
  <div class="row">
    <!-- Staying is the safe answer, so Return keeps Yee-haw running. -->
    <button class="stamp-button quiet" onclick={oncancel} use:focusOnMount>Stay</button>
    <button class="stamp-button danger" onclick={onconfirm}>Quit</button>
  </div>
</Dialog>

<style>
  .hat {
    display: flex;
    color: var(--orange-deep);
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
