<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import Button from "./Button.svelte";
  import Icon from "./Icon.svelte";
  import { icons, type IconName } from "./icons";
  import EntityPortrait from "../../domains/map/components/EntityPortrait.svelte";
  import { SETTLEMENT_SPRITES, SettlementStage } from "../../domains/map/entities";
  const { Story } = defineMeta({ title: "Foundations/Ivory", parameters: { layout: "padded" } });
  const chapters = [
    ["Foundations", "Palette, type and motion", "foundations-ivory--palette", "settings"],
    ["Controls", "Buttons, panels and badges", "ui-button--variants-and-sizes", "switch"],
    ["Interface", "Settlement and inspector", "game-interface--landfall", "settlement"],
    ["Map", "Buildings and construction", "map-mapentityrenderer--buildings-by-state", "map"],
  ] as const;
  const palette = [
    "navy",
    "ink",
    "ivory",
    "amber",
    "signal",
    "surface",
    "surface-sunken",
    "surface-raised",
    "line",
    "fg",
    "fg-muted",
    "fg-subtle",
    "success",
    "warning",
    "danger",
  ];
</script>

<Story name="Field guide" asChild>
  <main
    class="mx-auto my-6 max-w-5xl overflow-hidden rounded-tl-cut-lg rounded-br-cut-lg bg-navy shadow-overlay chamfer"
  >
    <div
      class="relative isolate overflow-hidden border-b-4 border-amber bg-linear-to-br from-surface-raised via-navy to-[#307e89] px-8 py-12 md:px-12"
    >
      <div class="absolute -right-4 -bottom-5 -z-10 origin-right scale-75 opacity-35 sm:scale-100 sm:opacity-100">
        <EntityPortrait sprite={SETTLEMENT_SPRITES[SettlementStage.City]} tint={0x2488b7} width={310} height={358} />
      </div>
      <div class="flex items-center gap-3 font-display text-base font-bold tracking-widest text-signal uppercase">
        <img alt="" src="./favicon.png" width="36" height="36" /> Asterra · Field guide
      </div>
      <h1 class="mt-7 font-display text-6xl leading-none font-bold tracking-wide text-ivory uppercase">Ivory</h1>
      <p class="mt-1 mb-6 max-w-sm text-lg text-ivory">The interface and artwork of Asterra</p>
      <a
        target="_top"
        href="./?path=/story/game-interface--ivory-landfall"
        class="inline-flex items-center gap-3 rounded-tl-cut-lg rounded-br-cut-lg bg-amber px-5 py-3 font-display text-lg font-bold text-ink uppercase chamfer hover:bg-ivory"
      >
        Explore Landfall <Icon name="chevron-right" size="lg" />
      </a>
    </div>
    <div class="ivory grid grid-cols-1 gap-px bg-line sm:grid-cols-2">
      {#each chapters as [title, subtitle, id, icon] (id)}
        <a
          target="_top"
          href={"./?path=/story/" + id}
          class="flex items-center gap-4 bg-surface px-6 py-5 hover:bg-surface-sunken"
        >
          <Icon name={icon} size="xl" class="text-accent" />
          <div class="grow">
            <h2 class="font-display text-xl font-bold uppercase">{title}</h2>
            <p class="text-sm text-fg-muted">{subtitle}</p>
          </div>
          <Icon name="chevron-right" />
        </a>
      {/each}
    </div>
  </main>
</Story>

<Story name="Palette" asChild>
  <div class="grid gap-5">
    {#each [false, true] as paper (paper)}
      <section class:ivory={paper} class="grid grid-cols-[repeat(auto-fit,minmax(120px,1fr))] gap-4 bg-surface p-5">
        {#each palette as color (color)}
          <div>
            <div
              class="mb-2 h-14 rounded-tl-cut-lg rounded-br-cut-lg border border-line chamfer"
              style:background={"var(--color-" + color + ")"}
            ></div>
            {color}
          </div>
        {/each}
      </section>
    {/each}
  </div>
</Story>
<Story name="Typography" asChild>
  <div class="ivory grid max-w-xl gap-4 p-6">
    <h1 class="font-display text-4xl font-bold tracking-wide uppercase">Landfall</h1>
    <p class="font-display text-xl font-bold tabular-nums">3,796 / 4,500</p>
    <p class="font-display text-sm font-bold tracking-widest text-accent uppercase">Capital / Colony</p>
    <p class="font-medium">1,204 more people needed to raise the settlement to a town.</p>
    <p class="text-sm text-fg-muted">Rajdhani for headings and figures · Barlow for descriptions</p>
  </div>
</Story>
<Story name="Iconography" asChild>
  <div class="grid grid-cols-[repeat(auto-fit,minmax(100px,1fr))] gap-3">
    {#each Object.keys(icons) as key (key)}
      <div class="flex flex-col items-center gap-2 bg-surface p-3 text-sm">
        <Icon
          name={key as IconName}
          size="xl"
          style={"color:var(--color-resource-" + key + ",var(--color-signal))"}
        />{key}
      </div>
    {/each}
  </div>
</Story>
<Story name="Spacing" asChild>
  <div class="grid gap-3">
    {#each [1, 2, 3, 4, 5, 6, 8, 12, 16] as step (step)}
      <div class="flex items-center gap-4">
        <span class="w-16 tabular-nums">{step * 4} px</span>
        <div class="h-4 bg-amber" style:width={"calc(var(--spacing)*" + step + ")"}></div>
      </div>
    {/each}
  </div>
</Story>
<Story name="Surfaces" asChild>
  <section class="w-dock overflow-hidden rounded-tl-cut-lg rounded-br-cut-lg bg-surface shadow-overlay chamfer">
    <h2 class="border-b-3 border-amber p-4 font-display text-2xl font-bold uppercase">Landfall</h2>
    <div class="ivory grid gap-3 p-4">
      <strong>Mine II</strong><span>340 metals left</span><Button variant="primary" icon="upgrade">Upgrade</Button>
    </div>
    <div class="p-3 text-signal">+8 metals per turn</div>
  </section>
</Story>
<Story name="Nation colors" asChild>
  <div class="flex flex-wrap gap-5">
    {#each [0x2488b7, 0xcb4731, 0xffac08, 0x45966a] as tint (tint)}
      <div class="grid justify-items-center gap-3">
        <EntityPortrait sprite={SETTLEMENT_SPRITES[1]} {tint} width={110} height={127} /><span
          class="flex items-center gap-2"
        >
          <i class="size-4" style:background={"#" + tint.toString(16)}></i>#{tint.toString(16)}
        </span>
      </div>
    {/each}
  </div>
</Story>
<Story name="Motion" asChild>
  <div class="flex flex-wrap items-center gap-6">
    <Button variant="primary" icon="turn">End turn</Button><span
      class="animate-dwell-ready bg-surface px-4 py-2 text-accent"
    >
      Concept ready
    </span>
    <p>Hover a control to see its transition. Reduced motion disables the pulse.</p>
  </div>
</Story>
