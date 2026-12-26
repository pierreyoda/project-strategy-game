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
<ul class="pointer-events-none m-0 flex list-none flex-wrap justify-center gap-x-1.5 gap-y-1 p-0" aria-label="Alerts">
  {#each alerts as alert (alert.id)}
    <li class="pointer-events-auto flex">
      <AlertIcon {alert} {open} {onFollow} onPutAway={() => onPutAway(alert.id)} />
    </li>
  {/each}
</ul>
