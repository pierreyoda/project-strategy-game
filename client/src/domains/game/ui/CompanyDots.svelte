<script lang="ts" module>
  import {
    type CompanyState,
    type EntityStrength,
    companyRows,
    companyStates,
    describeStrength,
  } from "../../map/entities";

  /**
   * A company's circle, like the counter's on the map, on a dark disc: a lit core in a soft glow, a
   * ring in the warning colour, or a faint socket.
   */
  const COMPANY_CLASSES: Record<CompanyState, string> = {
    active: "after:bg-white shadow-[0_0_6px_1px_rgb(191_233_255/0.6)]",
    suppressed: "after:border-[2.5px] after:border-warning",
    lost: "after:bg-white/10",
  };
</script>

<script lang="ts">
  type CompanyDotsProps = { strength: EntityStrength; size?: "sm" | "md"; class?: string };
  const { strength, size = "md", class: className }: CompanyDotsProps = $props();

  const described = $derived(describeStrength(strength));
  const lines = $derived(companyRows(companyStates(strength)));
</script>

<!-- A unit's companies, in two lines once there are many, as on its counter. -->
<span
  class={["grid w-fit gap-1", className]}
  style:grid-template-columns="repeat({lines[0].length}, auto)"
  role="img"
  title={described}
  aria-label={described}
>
  {#each lines.flat() as state, company (company)}
    <span
      class={[
        "relative rounded-full border border-line-strong bg-ground",
        "after:absolute after:inset-[2px] after:rounded-full after:content-['']",
        { sm: "size-2.5", md: "size-3.5" }[size],
        COMPANY_CLASSES[state],
      ]}
    ></span>
  {/each}
</span>
