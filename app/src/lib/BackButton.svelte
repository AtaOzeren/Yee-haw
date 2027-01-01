<script lang="ts">
  // Leads from a page back to the board: words over a thin line of light that points the way.
  interface Props {
    onclick: () => void;
  }

  let { onclick }: Props = $props();
</script>

<button {onclick}>
  Back to the board
  <span class="line" aria-hidden="true"></span>
</button>

<style>
  button {
    position: absolute;
    top: 5px;
    left: 18px;
    height: 27px;
    padding: 0 6px 7px 17px;
    font-size: 13px;
    line-height: 20px;
    color: var(--sand);
    transition: color 200ms ease;
  }

  button:hover {
    color: var(--gold);
  }

  /* Fades out like the light on the horizon. */
  .line {
    position: absolute;
    left: 0;
    bottom: 3px;
    width: 100%;
    height: 1.5px;
    background: linear-gradient(to right, var(--gold), transparent) no-repeat;
    background-size: 58% 100%;
    transition: background-size 420ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  button:hover .line {
    background-size: 118% 100%;
  }

  /* The arrowhead: two sides of a small square standing on its corner. */
  .line::before {
    content: "";
    position: absolute;
    left: 0;
    bottom: -3.25px;
    width: 7px;
    height: 7px;
    border: solid var(--gold);
    border-width: 0 0 1.5px 1.5px;
    transform: rotate(45deg);
    transition: transform 300ms cubic-bezier(0.3, 1.5, 0.5, 1);
  }

  button:hover .line::before {
    transform: translateX(-4px) rotate(45deg);
  }
</style>
