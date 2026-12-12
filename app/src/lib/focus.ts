/** Svelte action: focuses a field as soon as it appears, such as an inline rename box. */
export function focusOnMount(node: HTMLElement): void {
  node.focus();
}
