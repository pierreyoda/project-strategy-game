<script lang="ts" module>
  import type { AlertPlaceView, AlertView, OpenPlaces } from "../../state/alerts";
  import AlertIcon from "./AlertIcon.svelte";
</script>

<script lang="ts">
  type AlertRowProps = {
    /** The most pressing first. */
    alerts: readonly AlertView[];
    /** What is open of what alerts lead to: a click goes to the next. */
    open: OpenPlaces;
    onFollow: (place: AlertPlaceView) => void;
    onPutAway: (alert: string) => void;
  };
  const { alerts, open, onFollow, onPutAway }: AlertRowProps = $props();
</script>

<!--
  What there is to alert the player to, in the middle of the width it is given and on as many lines as it takes. Over
  the map, which stays the pointer's between them.
-->
<ul class="pointer-events-none m-0 flex list-none flex-wrap justify-center p-0" aria-label="Alerts">
  {#each alerts as alert (alert.id)}
    <li class="pointer-events-auto flex" data-level={alert.level}>
      <AlertIcon {alert} {open} {onFollow} onPutAway={() => onPutAway(alert.id)} />
    </li>
  {/each}
</ul>

<style>
  ul {
    container-type: inline-size;
    gap: 7px 6px;
  }
  /* Nine alerts fit beside the dock in a 335px strip. */
  @container (max-width:355px) {
    ul:has(> li:nth-child(9)) > li {
      --alert-width: 31px;
      --alert-height: 36px;
      --alert-icon: 16px;
    }
  }
  li[data-level="critical"] {
    --stripe: #ff9e86;
  }
  li[data-level="warning"] {
    --stripe: #ffcb78;
  }
  li[data-level="notice"] {
    --stripe: #86dfca;
  }
  li :global([role="tooltip"]) {
    --tooltip-border: #19394c;
    --color-fg: #153347;
    --color-fg-muted: #425b66;
    --color-fg-subtle: #546872;
    --color-line: #d4c7a6;
    --color-success: #176258;
    --color-danger: #aa392c;
    border-width: 1px;
    background: linear-gradient(120deg, #fff9e9, #f2e4c4);
    color: #284456;
    padding: 0;
    max-width: min(310px, 96vw);
    border-radius: 11px 0;
    font: 500 13px/1.35 var(--font-sans);
  }
</style>
