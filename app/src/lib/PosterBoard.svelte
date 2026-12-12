<script lang="ts">
  import type { Account } from "./api";
  import NewRiderPoster from "./NewRiderPoster.svelte";
  import Poster from "./Poster.svelte";

  interface Props {
    accounts: Account[];
    disabled: boolean;
    /** Command name of the account just switched to. */
    stampedCommand: string | null;
    onswitch: (account: Account) => void;
    onadd: (name: string) => void;
    onedit: (account: Account) => void;
    onremove: (account: Account) => void;
  }

  let {
    accounts,
    disabled,
    stampedCommand,
    onswitch,
    onadd,
    onedit,
    onremove,
  }: Props = $props();
</script>

<ul>
  {#each accounts as account, order (account.command)}
    <Poster
      {account}
      {order}
      {disabled}
      stamped={account.command === stampedCommand}
      {onswitch}
      {onedit}
      {onremove}
    />
  {/each}
  <NewRiderPoster order={accounts.length} {disabled} {onadd} />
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
