<script lang="ts">
  import Dialog from "./Dialog.svelte";

  interface Props {
    count: number;
    onconfirm: () => void;
    oncancel: () => void;
  }

  let { count, onconfirm, oncancel }: Props = $props();
</script>

<Dialog>
  <div class="card parchment" role="alertdialog" aria-modal="true" aria-labelledby="sessions-title">
    <h2 id="sessions-title" class="display">Hold your horses</h2>
    <p>
      {count} Claude Code {count === 1 ? "session is" : "sessions are"} still riding.
      {count === 1 ? "It keeps" : "They keep"} the old login and may save it back when it refreshes.
    </p>
    <p class="typewriter note">Closing them first is safest.</p>
    <div class="row">
      <button class="stamp-button quiet" onclick={oncancel}>Wait</button>
      <button class="stamp-button" onclick={onconfirm}>Ride anyway</button>
    </div>
  </div>
</Dialog>

<style>
  .card {
    width: 260px;
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 9px;
    text-align: center;
  }

  h2 {
    margin: 0;
    font-size: 19px;
    color: var(--brick);
  }

  p {
    margin: 0;
  }

  .note {
    font-size: 11px;
    color: var(--ink-faded);
  }

  .row {
    display: flex;
    justify-content: center;
    gap: 8px;
  }
</style>
