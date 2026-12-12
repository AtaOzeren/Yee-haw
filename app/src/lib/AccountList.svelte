<script lang="ts">
  import type { Account } from "./api";
  import AccountRow from "./AccountRow.svelte";
  import AddAccount from "./AddAccount.svelte";

  interface Props {
    accounts: Account[];
    disabled: boolean;
    onswitch: (account: Account) => void;
    onadd: (name: string) => void;
    onrename: (account: Account, name: string) => void;
    onremove: (account: Account) => void;
  }

  let { accounts, disabled, onswitch, onadd, onrename, onremove }: Props = $props();
</script>

<ul>
  {#each accounts as account (account.command)}
    <AccountRow {account} {disabled} {onswitch} {onrename} {onremove} />
  {/each}
</ul>
<AddAccount {disabled} {onadd} />

<style>
  ul {
    list-style: none;
    margin: 0 0 10px;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
</style>
