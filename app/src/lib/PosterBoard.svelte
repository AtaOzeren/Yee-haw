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
    onrename: (account: Account, name: string) => void;
    onchangelook: (account: Account) => void;
    onremove: (account: Account) => void;
  }

  let {
    accounts,
    disabled,
    stampedCommand,
    onswitch,
    onadd,
    onrename,
    onchangelook,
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
      {onrename}
      {onchangelook}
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
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 16px 14px;
  }
</style>
