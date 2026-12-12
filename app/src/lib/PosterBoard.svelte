<script lang="ts">
  import type { Account } from "./api";
  import Poster from "./Poster.svelte";

  interface Props {
    accounts: Account[];
    disabled: boolean;
    /** Command name of the account just switched to. */
    stampedCommand: string | null;
    /** True only while the app is starting: the posters are hung up one after another. */
    entering: boolean;
    onswitch: (account: Account) => void;
    onedit: (account: Account) => void;
    onremove: (account: Account) => void;
  }

  let {
    accounts,
    disabled,
    stampedCommand,
    entering,
    onswitch,
    onedit,
    onremove,
  }: Props = $props();
</script>

<ul>
  {#each accounts as account, order (account.command)}
    <Poster
      {account}
      {disabled}
      stamped={account.command === stampedCommand}
      entrance={entering ? order : null}
      {onswitch}
      {onedit}
      {onremove}
    />
  {/each}
</ul>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    /* Two columns in the menu bar panel; as many as fit in the app window. */
    grid-template-columns: repeat(auto-fill, minmax(146px, 1fr));
    gap: 16px 14px;
  }
</style>
