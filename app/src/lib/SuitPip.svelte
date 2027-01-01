<script lang="ts" module>
  export type Suit = "spades" | "clubs" | "diamonds";
</script>

<script lang="ts">
  interface Props {
    suit: Suit;
  }

  let { suit }: Props = $props();

  const OUTLINES: Record<Suit, string> = {
    spades:
      "M8 .8c2.2 3.2 6.4 4.9 6.4 8.4 0 2.9-3.4 4-5.2 1.9.1 2 .8 3.2 2 4.1H4.8c1.2-.9 1.9-2.1 2-4.1C5 13.2 1.6 12.1 1.6 9.2 1.6 5.7 5.8 4 8 .8Z",
    clubs:
      "M8 1a3.3 3.3 0 0 1 2.7 5.2 3.3 3.3 0 1 1-1.5 5.3c.2 1.7.9 2.8 2 3.7H4.8c1.1-.9 1.8-2 2-3.7a3.3 3.3 0 1 1-1.5-5.3A3.3 3.3 0 0 1 8 1Z",
    diamonds: "M8 .8 13.4 8 8 15.2 2.6 8Z",
  };
</script>

<svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor" aria-hidden="true">
  <path d={OUTLINES[suit]} />
</svg>
