<script lang="ts">
  import { onMount } from "svelte";

  import EntityPortrait from "../../../map/components/EntityPortrait.svelte";
  import { SETTLEMENT_SPRITES, SettlementStage } from "../../../map/entities";
  import { nationColor } from "../../nations";
  import TurnPlanet from "../toolbar/TurnPlanet.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";
  import type { IconName } from "../../../../shared/ui/icons";
  import Button from "../../../../shared/ui/Button.svelte";
  import { formatQuantity } from "../../resources";
  import type { Ending } from "../../state/ending";

  type EndingCardProps = {
    ending: Ending;
    tint?: number;
    /** Put it away, for the player to look at the map. */
    onMap: () => void;
    onNewGame: () => void;
  };
  const { ending, tint = nationColor(0), onMap, onNewGame }: EndingCardProps = $props();

  const id = $props.id();
  let card: HTMLElement;
  // what is under it is out of reach: the keyboard starts from here
  onMount(() => card.focus());

  const list = new Intl.ListFormat("en-US");
  const figures = $derived.by(() => {
    const rows: { label: string; value: string; icon: IconName }[] = [
      { label: "Turn", value: String(ending.turn), icon: "turn" },
    ];
    if (ending.won) {
      rows.push(
        { label: "Settlements", value: String(ending.settlements), icon: "settlement" },
        { label: "People", value: formatQuantity(ending.people), icon: "population" },
      );
    } else if (ending.winner !== null) {
      rows.push({ label: "Won by", value: ending.winner, icon: "territory" });
    }
    return rows;
  });
</script>

<div class="veil">
  <div
    class="ending"
    class:lost={!ending.won}
    role="dialog"
    aria-labelledby="{id}-title"
    tabindex="-1"
    bind:this={card}
  >
    <header>
      <div class="art" aria-hidden="true">
        <div class="sun"></div>
        <div class="planet"><TurnPlanet /></div>
        <div class="ridge"></div>
        <div class="city">
          <EntityPortrait sprite={SETTLEMENT_SPRITES[SettlementStage.City]} {tint} width={122} height={141} />
        </div>
      </div>
      <div class="headline">
        <div class="eyebrow">
          {!ending.won && ending.winner === null ? "Nation eliminated" : "Campaign complete"}
        </div>
        <h2 id="{id}-title">{ending.won ? "Victory" : "Defeat"}</h2>
      </div>
    </header>
    <div class="body">
      <p>
        {#if ending.won}{list.format(ending.fallen)}
          {ending.fallen.length === 1 ? "has" : "have"} fallen.{:else}{ending.seat} was your last settlement.{#if ending.winner === null}<br
            />The other nations play on.{/if}{/if}
      </p>
      <dl>
        {#each figures as { label, value, icon } (label)}
          <div>
            <dt><Icon name={icon} size="sm" />{label}</dt>
            <dd>{value}</dd>
          </div>
        {/each}
      </dl>
    </div>
    <footer>
      <Button onclick={onMap}>See the map</Button><Button variant="primary" onclick={onNewGame}>New game</Button>
    </footer>
  </div>
</div>

<style>
  .veil {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: safe center;
    overflow: auto;
    background: radial-gradient(ellipse, #06233a40, #061c30a8);
    padding: 100px 12px 25px;
  }
  .ending {
    border: 1px solid #0b2436;
    border-radius: 17px 0;
    corner-shape: bevel;
    box-shadow:
      0 12px 38px #03172766,
      0 2px 6px #04182755;
    font-family: var(--font-display);
    --gold: #ffcf80;
    --ink: #122f43;

    width: min(446px, 100%);
    overflow: hidden;
    background: linear-gradient(112deg, #fff9ea, #f3e7cc);
    color: var(--ink);
    outline: none;
    text-align: center;
  }
  .lost {
    --gold: #ffae8d;
  }
  header {
    position: relative;
    isolation: isolate;
    background: linear-gradient(145deg, #244d60, #0c283f);
    color: #fff4d8;
    border-bottom: 3px solid var(--gold);
    overflow: hidden;
  }
  .art {
    position: relative;
    height: 119px;
    background: radial-gradient(ellipse at 50% 120%, #ffda88 12%, #df9161 36%, #386777 68%, #132e45);
    overflow: hidden;
  }
  .sun,
  .sun:before,
  .sun:after {
    position: absolute;
    border-radius: 50%;
    border: 1px solid #fff4bd75;
  }
  .sun {
    left: 50%;
    top: 16px;
    transform: translateX(-50%);
    width: 143px;
    height: 143px;
    background: linear-gradient(#fff5b9, #f2ab62);
  }
  .sun:before,
  .sun:after {
    content: "";
    inset: -13px;
  }
  .sun:after {
    inset: -37px;
  }
  .ridge {
    position: absolute;
    inset: 0;
    background: #255066;
    clip-path: polygon(0 42%, 13% 64%, 19% 57%, 36% 86%, 57% 91%, 81% 60%, 86% 66%, 100% 38%, 100% 100%, 0 100%);
  }
  .art:after {
    content: "";
    position: absolute;
    inset: 0;
    background: linear-gradient(transparent 62%, #122f43);
  }
  .city {
    position: absolute;
    top: -10px;
    left: 50%;
    transform: translateX(-50%);
  }
  .lost .art {
    filter: grayscale(0.74);
  }
  .lost .city {
    opacity: 0.68;
  }
  .headline {
    padding: 0 18px 10px;
    position: relative;
    background: #122f43;
  }
  .eyebrow,
  dt {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    font-weight: 700;
    text-transform: uppercase;
  }
  .eyebrow {
    letter-spacing: 2px;
    font-size: 12px;
    color: var(--gold);
  }
  .eyebrow:before,
  .eyebrow:after {
    content: "";
    height: 1px;
    width: 40px;
    background: currentColor;
    opacity: 0.5;
  }
  h2 {
    font: 700 40px/1 var(--font-display);
    letter-spacing: 0.1em;
    padding-left: 0.1em;
    text-transform: uppercase;
    margin: 2px 0 0;
  }
  .body {
    padding: 10px 16px 12px;
  }
  p {
    font: 500 15px/1.35 var(--font-sans);
    margin: 0 0 9px;
    overflow-wrap: anywhere;
  }

  dl {
    display: flex;
    margin: 0;
    gap: 6px;
  }
  dl div {
    flex: 1;
    background: #18394c;
    padding: 7px 5px;
    border-radius: 6px 0;
    corner-shape: bevel;
  }
  dt {
    color: var(--gold);
    letter-spacing: 0.7px;
    font-size: 12px;
  }
  dd {
    color: #fff3dc;
    font: 700 23px/1.1 var(--font-display);
    font-variant-numeric: tabular-nums;
    margin: 2px 0 0;
    overflow-wrap: anywhere;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 12px;
    padding: 10px;
    background: linear-gradient(110deg, #1d4156, #102b40);
  }

  .planet {
    position: absolute;
    left: 79%;
    top: 32%;
    transform: translate(-50%, -50%);
    width: 46px;
  }
  .planet :global(div) {
    width: 100%;
  }
  .planet:before {
    content: "";
    position: absolute;
    inset: 23% -45%;
    border: 1px solid #ffdc988c;
    border-radius: 50%;
    transform: rotate(-18deg);
  }
  .art:before {
    content: "";
    position: absolute;
    width: 3px;
    height: 3px;
    border-radius: 50%;
    left: 10%;
    top: 21%;
    background: #ffeeb6;
    box-shadow:
      49px 17px #ffda9d,
      82px -9px #fff5cd,
      17px 38px #fff8cc,
      267px -16px #fff8cc,
      365px 5px #ffe2ac;
  }
  @media (width<380px) {
    .planet {
      left: 84%;
    }
  }
  @media (width<430px) {
    dt {
      font-size: 11px;
      gap: 3px;
    }
    .body {
      padding: 12px 8px;
    }
    footer {
      gap: 6px;
      padding: 9px;
    }
  }
</style>
