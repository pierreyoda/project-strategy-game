<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import MapStoryStage from "../../map/components/MapStoryStage.svelte";
  import MapEntityRenderer from "../../map/components/MapEntityRenderer.svelte";
  import MapParticleRenderer from "../../map/components/MapParticleRenderer.svelte";
  import DepositRenderer from "../../map/components/DepositRenderer.svelte";
  import { map, entities as base, deposits } from "./landfallMap";
  import IvoryScene from "./IvoryScene.svelte";
  import { YOU } from "./tile/tileSamples";

  import { midGame } from "./toolbar/toolbarSamples";
  import type { SelectedUnit } from "../state/activeGame.svelte";
  import type { ReplacementView } from "../state/combat";
  import type { UnitPay } from "../state/divisions";
  import type { UnitSupply } from "../state/outposts";
  import { experienceOf } from "../state/experience";
  import { COMBAT, TIERS } from "../state/testWorld";
  import UnitPanel from "./UnitPanel.svelte";

  import { unitDrawing, unitTypeName } from "../../map/entities";
  import ConceptChain from "./concepts/ConceptChain.svelte";
  import { createConceptChain } from "./concepts/chain.svelte";
  const { Story } = defineMeta({ title: "Game/Units/On the map", parameters: { layout: "fullscreen" } });

  const PAID: UnitPay = { upkeep: { credits: 1 }, unpaid: false, short: false, returned: { small_arms: 1500 } };

  const unit = (supply: UnitSupply, movementLeft: number, suppressed = 0, pay = PAID): SelectedUnit => ({
    id: 0,
    tile: 12,
    skipped: false,
    supply,
    pay,
    combat: COMBAT,
    spent: movementLeft === 0,
    replacement: null,
    experience: experienceOf(TIERS, { tier: TIERS[0], experience: 12 }, null),
    unit: {
      id: 0,
      tile: 12,
      owner: 0,
      strength: { companies: 8, suppressed, lost: 0 },
      type: "infantry_division",
      movement: 4,
      movementLeft,
      sight: 2,
      attack: 2,
      defence: 2,
      hasAttacked: false,
      dugIn: false,
      upkeep: pay.upkeep,
      turnsUnsupplied: supply.turns,
      tier: TIERS[0],
      experience: 12,
    },
  });

  const REPLACEMENT = {
    refusal: null,
    cost: { credits: 33, small_arms: 480, vehicles: 3 },
    people: 160,
    experience: 111,
    lacking: [],
  } satisfies ReplacementView;

  const roster = [
    { type: "motorized_division", x: -2, y: 0, experience: 124, attack: 4, defence: 3 },
    { type: "light_tank_division", x: 2, y: -2, experience: 186, attack: 6, defence: 4 },
    { type: "infantry_division", x: -3.5, y: 1, experience: 53, attack: 2, defence: 2 },
  ];
  const tileOf = (i: number) => (roster[i].y + 6) * map.columns + Math.floor(roster[i].x + 9);
  function initial(): SelectedUnit[] {
    return roster.map(({ type, attack, defence, experience }, i) => {
      const u = unit({ turns: i === 1 ? 3 : 0, supplied: i !== 1 }, i === 1 ? 2 : 4, i === 1 ? 2 : 0, {
        ...PAID,
        upkeep: { credits: i === 0 ? 2 : 1 },
        short: i === 1,
      });
      const tier = TIERS.findLast((t) => t.from <= experience)!;
      const replacement = i === 0 ? REPLACEMENT : null;
      const id = i + 6,
        tile = tileOf(i);
      return {
        ...u,
        id,
        tile,
        replacement,
        experience: experienceOf(TIERS, { tier, experience }, replacement),
        unit: {
          ...u.unit,
          id,
          tile,
          type,
          tier,
          experience,
          movement: 4 + tier.bonuses.movement,
          attack,
          defence,
          dugIn: i === 0,
          strength: { ...u.unit.strength, companies: i === 0 ? 5 : 8, lost: i === 0 ? 1 : 0 },
        },
      };
    });
  }
</script>

<script lang="ts">
  const chain = createConceptChain();
  let idx = $state(0),
    locked = $state(false);
  let units = $state(initial()),
    stocks = $state(structuredClone(midGame));
  const selected = $derived(units[idx]);
  const next = $derived(
    Array.from({ length: Math.max(0, units.length - 1) }, (_, i) => (i + idx + 1) % units.length).find(
      (i) => !units[i].skipped && !units[i].spent,
    ),
  );
  const entities = $derived([
    ...base.filter((e) => !roster.some((_, i) => tileOf(i) === e.tile)),
    ...units.map((u) => ({
      tile: u.tile,
      id: u.tile,
      ...unitDrawing(u.unit.type)!,
      tint: YOU.color,
      strength: u.unit.strength,
      chevrons: u.unit.tier?.chevrons,
      spent: u.skipped || u.spent,
    })),
  ]);
  function skip() {
    selected.skipped = true;
    if (next !== undefined) idx = next;
  }
  function replace() {
    if (locked || !selected.replacement) return;
    for (const [key, cost] of Object.entries(REPLACEMENT.cost)) stocks[key as keyof typeof stocks].quantity -= cost;
    selected.unit.strength.lost--;
    selected.unit.experience = REPLACEMENT.experience;
    selected.experience = experienceOf(TIERS, selected.unit, null);
    selected.replacement = null;
  }
  function disband() {
    if (locked) return;
    stocks.small_arms.quantity = Math.min(
      stocks.small_arms.limit ?? Infinity,
      stocks.small_arms.quantity + (selected.pay.returned.small_arms ?? 0),
    );
    units.splice(idx, 1);
    idx = Math.max(0, Math.min(idx, units.length - 1));
  }
  function reset() {
    idx = 0;
    units = initial();
    stocks = structuredClone(midGame);
    locked = false;
  }
</script>

<Story name="Landfall" asChild>
  <div
    class="scene"
    style:--pan-x={selected ? -roster[selected.id - 6].x * 122 + "px" : "0px"}
    style:--pan-y={selected ? -roster[selected.id - 6].y * 105.6 + "px" : "0px"}
  >
    <IvoryScene {stocks} unitView>
      {#snippet terrain()}
        <div class="absolute -top-[704px] -left-[1158px]">
          <MapStoryStage {map} zoom={2.2}>
            {#snippet children(pixi, layout)}
              <DepositRenderer {pixi} {map} {layout} {deposits} />
              <MapEntityRenderer {pixi} {map} {layout} {entities} />
              <MapParticleRenderer {pixi} {map} {layout} {entities} {deposits} />
            {/snippet}
          </MapStoryStage>
        </div>

        {#each units as u, i (u.id)}
          {@const pos = roster[u.id - 6]}
          <button
            class="tile"
            class:ranked={u.unit.tier?.chevrons}
            style:left={pos.x * 122 + "px"}
            style:top={pos.y * 105.6 + "px"}
            aria-label={"Select " + unitTypeName(u.unit.type)}
            aria-pressed={i === idx}
            onclick={() => (idx = i)}
          >
            <svg viewBox="0 0 122 141" aria-hidden="true">
              <polygon points="61,2 120,36 120,105 61,139 2,105 2,36" />
            </svg>
          </button>
        {/each}
      {/snippet}
      {#snippet study()}
        <div class="orders">
          {#if selected}
            <UnitPanel
              {selected}
              viewer={YOU.nation}
              {chain}
              hasNext={next !== undefined}
              unavailable={locked ? "Wait for the turn to resolve" : null}
              onSkip={skip}
              onNext={() => {
                if (next !== undefined) idx = next;
              }}
              onReplace={replace}
              onDisband={disband}
            />
          {/if}
          <div class="tools">
            <button aria-pressed={locked} onclick={() => (locked = !locked)}>Resolving</button><button onclick={reset}>
              Reset
            </button>
          </div>
        </div>
        <ConceptChain {chain} />
      {/snippet}
    </IvoryScene>
  </div>
</Story>

<style>
  .scene :global(.world) {
    translate: calc(var(--pan-x) - 14vw) var(--pan-y);
    transition: translate 0.35s ease;
  }
  .tile {
    position: absolute;
    width: 122px;
    height: 141px;
    transform: translate(-50%, -50%);
    cursor: pointer;
    clip-path: polygon(50% 0, 100% 25%, 100% 75%, 50% 100%, 0 75%, 0 25%);
  }
  .tile svg {
    fill: transparent;
    stroke: transparent;
    stroke-width: 4;
  }
  /* The game's selection is below the sprites. Leave its shield clear of this story's SVG outline. */
  .tile.ranked svg {
    mask-image: radial-gradient(circle at 83% 23%, transparent 12px, black 13px);
  }
  .tile:is(:hover, :focus-visible, [aria-pressed="true"]) svg {
    stroke: var(--color-amber);
    fill: #ffbd5b12;
  }
  .orders {
    position: fixed;
    right: 16px;
    bottom: 16px;
    width: min(462px, calc(100vw - 32px));
    max-height: calc(100dvh - var(--spacing-toolbar) - 32px);
    overflow: auto;
    scrollbar-width: thin;
  }
  .tools {
    display: flex;
    gap: 2px;
    margin-bottom: 8px;
  }
  .tools button {
    background: #142d40;
    color: var(--color-ivory);
    font: 700 15px var(--font-display);
    flex: 1;
    padding: 7px 3px;
    cursor: pointer;
  }
  .tools {
    width: 174px;
    margin: 8px 0 0 auto;
  }
  .tools button {
    font-size: 13px;
    padding: 4px;
  }
  .orders button:hover {
    background: #315c6b;
  }
  .orders button[aria-pressed="true"] {
    color: var(--color-ink);
    background: var(--color-amber);
  }
  @media (prefers-reduced-motion: reduce) {
    .scene :global(.world) {
      transition: none;
    }
  }
</style>
