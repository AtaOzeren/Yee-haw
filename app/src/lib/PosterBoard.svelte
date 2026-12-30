<script lang="ts">
  import type { Account } from "./api";
  import Poster from "./Poster.svelte";
  import type { ServiceName } from "./services";

  interface Props {
    service: ServiceName;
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
    service,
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
      {service}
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
    /* As many columns as fit the window; the posters keep their size. */
    grid-template-columns: repeat(auto-fill, minmax(188px, 1fr));
    gap: 22px 20px;
  }
</style>
