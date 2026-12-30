<script lang="ts">
  import Dialog from "./Dialog.svelte";
  import { wordsOf, type ServiceName } from "./services";

  interface Props {
    service: ServiceName;
    count: number;
    onconfirm: () => void;
    oncancel: () => void;
  }

  let { service, count, onconfirm, oncancel }: Props = $props();
</script>

<Dialog labelledby="sessions-title" role="alertdialog">
  <h2 id="sessions-title" class="display">Hold your horses</h2>
  <p>
    {count} {wordsOf(service).cli} {count === 1 ? "session is" : "sessions are"} still riding.
    {count === 1 ? "It keeps" : "They keep"} the old login and may save it back when it refreshes.
  </p>
  <p class="typewriter note">Closing them first is safest.</p>
  <div class="row">
    <button class="stamp-button quiet" onclick={oncancel}>Wait</button>
    <button class="stamp-button" onclick={onconfirm}>Ride anyway</button>
  </div>
</Dialog>

<style>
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
