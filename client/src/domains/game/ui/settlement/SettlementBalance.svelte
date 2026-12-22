<script lang="ts">
  import Icon from "../../../../shared/ui/Icon.svelte";
  import { RESOURCE_NAMES, formatChange } from "../../resources";
  import type { SettlementBalance } from "../../state/settlement";

  type SettlementBalanceProps = {
    balance: SettlementBalance;
  };
  const { balance }: SettlementBalanceProps = $props();
</script>

{#snippet figure(change: number)}
  <td class={change > 0 ? "text-success" : change < 0 ? "text-danger" : "text-fg-subtle"}>
    {change === 0 ? "·" : formatChange(change)}
  </td>
{/snippet}

<!-- What the settlement makes and takes next turn, building by building, as the simulation forecasts it. -->
<table>
  <thead>
    <tr>
      <th scope="col">Each turn</th>
      {#each balance.resources as resource (resource)}
        <th scope="col">
          <Icon
            name={resource}
            size="sm"
            label={RESOURCE_NAMES[resource]}
            class="ml-auto"
            style="color: var(--color-resource-{resource})"
          />
        </th>
      {/each}
    </tr>
  </thead>
  <tbody>
    {#each balance.rows as { building, name, at, note, changes } (building ?? name)}
      <tr>
        <th scope="row">
          {name}
          {#if at}
            <span class="block text-xs leading-3.5 text-fg-subtle tabular-nums">
              {at.col}, {at.row}{note ? ` · ${note}` : ""}
            </span>
          {/if}
        </th>
        {#each balance.resources as resource (resource)}{@render figure(changes[resource] ?? 0)}{/each}
      </tr>
    {/each}
  </tbody>
  <tfoot>
    <tr>
      <th scope="row">Total</th>
      {#each balance.resources as resource (resource)}{@render figure(balance.total[resource] ?? 0)}{/each}
    </tr>
  </tfoot>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  th,
  td {
    height: 30px;
    padding: 2px 0 2px 8px;
    border-bottom: 1px solid var(--color-line);
    font: 600 15px/18px var(--font-display);
    text-align: right;
  }
  th:first-child {
    padding-left: 0;
    font: 400 14px/18px var(--font-sans);
    text-align: left;
  }
  thead th {
    height: 24px;
  }
  thead th:first-child {
    font: 600 11px/16px var(--font-display);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--color-fg-subtle);
  }
  tfoot th,
  tfoot td {
    height: 34px;
    border-bottom: 0;
    font-size: 17px;
  }
  tfoot th:first-child {
    font-size: 14px;
    font-weight: 600;
  }
</style>
