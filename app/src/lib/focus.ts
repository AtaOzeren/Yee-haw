/** Svelte action: focuses a field as soon as it appears, such as an inline rename box. */
export function focusOnMount(node: HTMLElement): void {
  node.focus();
}

/** Svelte action: focuses a text field and selects its text, so typing replaces it. */
export function selectOnMount(node: HTMLInputElement): void {
  node.focus();
  node.select();
}
