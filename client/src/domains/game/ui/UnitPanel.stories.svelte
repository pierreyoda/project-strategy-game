<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import type { ComponentProps } from "svelte";
  import { expect, fn } from "storybook/test";

  import type { SelectedUnit } from "../state/activeGame.svelte";
  import type { ReplacementView } from "../state/combat";
  import type { UnitPay } from "../state/divisions";
  import type { UnitSupply } from "../state/outposts";
  import { experienceOf } from "../state/experience";
  import { COMBAT, TIERS } from "../state/testWorld";
  import UnitPanel from "./UnitPanel.svelte";

  const { Story } = defineMeta({
    title: "Game/Unit panel",
    component: UnitPanel,
    tags: ["autodocs"],
    args: { viewer: 0, hasNext: true, onSkip: fn(), onNext: fn(), onReplace: fn(), onDisband: fn() },
    parameters: { layout: "fullscreen" },
  });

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
    experience: 0,
    lacking: [],
  } satisfies ReplacementView;
  /** A motorized division that lost a company, and has learned so much: a replacement takes a tenth of it away. */
  const worn = (overrides: Partial<SelectedUnit["unit"]>, offer: ReplacementView, experience = 12): SelectedUnit => {
    const tier = TIERS.findLast(({ from }) => from <= experience)!;
    const replacement = offer.refusal === null ? { ...offer, experience: Math.round(experience * 0.9) } : offer;
    const whole = unit({ turns: 0, supplied: true }, 4, 0, { ...PAID, upkeep: { credits: 2 } });
    return {
      ...whole,
      replacement,
      experience: experienceOf(TIERS, { tier, experience }, replacement),
      unit: {
        ...whole.unit,
        type: "motorized_division",
        strength: { companies: 5, suppressed: 0, lost: 1 },
        attack: 4,
        defence: 3,
        tier,
        experience,
        movement: 4 + tier.bonuses.movement,
        ...overrides,
      },
    };
  };
</script>

{#snippet onMap(args: ComponentProps<typeof UnitPanel>)}
  <!-- stands in for the map, which the panel's glass lets show through -->
  <div class="flex bg-[repeating-linear-gradient(60deg,#173a2a_0_24px,#1d4a8a_24px_48px,#7a5a2c_48px_72px)] p-8">
    <UnitPanel {...args} />
  </div>
{/snippet}

<Story name="Dug in, a company to replace" args={{ selected: worn({ dugIn: true }, REPLACEMENT) }} template={onMap} />

<Story name="Hardened" args={{ selected: worn({}, REPLACEMENT, 46) }} template={onMap} />

<Story
  name="Veteran"
  args={{ selected: worn({ dugIn: true }, REPLACEMENT, 124) }}
  template={onMap}
  play={async ({ canvas }) => {
    const bar = canvas.getByRole("progressbar", { name: "Experience" });
    await expect(bar).toHaveAttribute("aria-valuetext", "Veteran, 124 XP, 36 XP to Elite");
    await expect(bar).toHaveAttribute("aria-valuenow", "44");
    await expect(bar).toHaveAttribute("aria-valuemax", "80");
  }}
/>

<!-- Recruits would have it lose its tier. -->
<Story name="Barely a veteran" args={{ selected: worn({ dugIn: true }, REPLACEMENT, 84) }} template={onMap} />

<Story name="Elite" args={{ selected: worn({ dugIn: true }, REPLACEMENT, 190) }} template={onMap} />

<!-- It attacked, and what it lost cannot be paid for yet. -->
<Story
  name="Has attacked, a vehicle short"
  args={{
    selected: worn(
      { hasAttacked: true, movementLeft: 0, strength: { companies: 5, suppressed: 1, lost: 1 } },
      { ...REPLACEMENT, lacking: [{ resource: "vehicles", missing: 1, turns: 2, noRoom: false }] },
    ),
  }}
  template={onMap}
/>

<Story
  name="A company that cannot be replaced"
  args={{ selected: worn({}, { refusal: "one was replaced already this turn" }) }}
  template={onMap}
/>

<Story name="In supply" args={{ selected: unit({ turns: 0, supplied: true }, 4) }} template={onMap} />

<!-- It just left it: nothing lost yet, and what ending the turn there would cost. -->
<Story name="Beyond supply" args={{ selected: unit({ turns: 0, supplied: false }, 1) }} template={onMap} />

<Story name="Out for a turn" args={{ selected: unit({ turns: 1, supplied: false }, 4, 1) }} template={onMap} />

<Story name="Out for longer" args={{ selected: unit({ turns: 3, supplied: false }, 2, 2) }} template={onMap} />

<Story name="Back in supply" args={{ selected: unit({ turns: 3, supplied: true }, 0, 2) }} template={onMap} />

<!-- The next turn leaves nothing for it: nothing lost yet. -->
<Story
  name="About to go unpaid"
  args={{ selected: unit({ turns: 0, supplied: true }, 4, 0, { ...PAID, short: true }) }}
  template={onMap}
/>

<Story
  name="Unpaid for longer"
  args={{ selected: unit({ turns: 3, supplied: true }, 2, 2, { ...PAID, unpaid: true, short: true }) }}
  template={onMap}
/>

<!-- For little back: it asks first. -->
<Story
  name="Being disbanded"
  args={{ selected: unit({ turns: 0, supplied: true }, 4) }}
  template={onMap}
  play={async ({ args, canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Disband" }));
    await expect(args.onDisband).not.toHaveBeenCalled();
    await expect(canvas.getByRole("button", { name: "Confirm" })).toHaveAccessibleDescription(
      "Only 1,500 small arms come back: its people do not return",
    );
  }}
/>

<!-- The stock is full: what it leaves would have nowhere to go. -->
<Story
  name="Being disbanded, for nothing back"
  args={{ selected: unit({ turns: 0, supplied: true }, 4, 0, { ...PAID, returned: {} }) }}
  template={onMap}
  play={async ({ canvas, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Disband" }));
    await expect(canvas.getByRole("button", { name: "Confirm" })).toHaveAccessibleDescription(
      "Nothing comes back: its people do not return",
    );
  }}
/>
