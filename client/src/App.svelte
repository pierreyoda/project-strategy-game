<script lang="ts">
  import GameSessionView from "./domains/game/ui/GameSessionView.svelte";
  import PlanetGeneratorTestBench from "./domains/map/components/PlanetGeneratorTestBench.svelte";
  import Button from "./shared/ui/Button.svelte";

  import MainMenu from "./domains/menu/MainMenu.svelte";
  import { hasReloadedGame } from "./domains/game/session/hotReload";

  let view = $state<"menu" | "game" | "planets">(hasReloadedGame() ? "game" : "menu");
  function leaveGame() {
    if (window.confirm("Return to the main menu? Your current game will be lost.")) view = "menu";
  }
</script>

<div class="relative size-full">
  {#if view === "menu"}
    <MainMenu newGame={() => (view = "game")} planets={() => (view = "planets")} />
  {:else if view === "game"}
    <GameSessionView>
      {#snippet menu()}
        <Button size="sm" variant="ghost" onclick={leaveGame}>Main menu</Button>
      {/snippet}
    </GameSessionView>
  {:else}
    <PlanetGeneratorTestBench />
    <div class="absolute bottom-3 left-3">
      <Button size="sm" variant="ghost" onclick={() => (view = "menu")}>Main menu</Button>
    </div>
  {/if}
</div>
