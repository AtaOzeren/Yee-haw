<script lang="ts">
  interface Props {
    count: number;
    onconfirm: () => void;
    oncancel: () => void;
  }

  let { count, onconfirm, oncancel }: Props = $props();
</script>

<div class="question" role="alertdialog" aria-labelledby="sessions-title">
  <h2 id="sessions-title">
    {count} Claude Code {count === 1 ? "session is" : "sessions are"} running
  </h2>
  <p>
    {count === 1 ? "It keeps" : "They keep"} the old login and may save it back when it refreshes.
    Closing them first is safest.
  </p>
  <div class="buttons">
    <button class="secondary" onclick={oncancel}>Cancel</button>
    <button class="primary" onclick={onconfirm}>Continue anyway</button>
  </div>
</div>

<style>
  .question {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px;
    border-radius: var(--radius);
    border: 1px solid var(--orange);
    background: var(--leather-raised);
  }

  h2 {
    margin: 0;
    font-size: 14px;
  }

  p {
    margin: 0;
  }

  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 6px;
  }
</style>
