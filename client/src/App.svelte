<script lang="ts">
  import GameSessionView from "./domains/game/ui/GameSessionView.svelte";
  import PlanetGeneratorTestBench from "./domains/map/components/PlanetGeneratorTestBench.svelte";
  import Button from "./shared/ui/Button.svelte";

  /** Until there is a main menu, the two things there are to look at. */
  let view = $state<"game" | "planets">("game");
</script>

<div class="relative size-full">
  {#if view === "game"}
    <GameSessionView>
      {#snippet menu()}
        <Button size="sm" variant="ghost" onclick={() => (view = "planets")}>Planet generator</Button>
      {/snippet}
    </GameSessionView>
  {:else}
    <PlanetGeneratorTestBench />
    <div class="absolute bottom-3 left-3">
      <Button size="sm" variant="ghost" onclick={() => (view = "game")}>Game</Button>
    </div>
  {/if}
</div>
