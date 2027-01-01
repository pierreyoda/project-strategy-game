<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";

  type PanelProps = HTMLAttributes<HTMLElement> & {
    title?: string;
    eyebrow?: string;
    illustration?: Snippet;
    /** `glass` lets the map show through, `inset` is a well nested in another panel. */
    variant?: "solid" | "glass" | "inset" | "ivory";
    padding?: "none" | "sm" | "md";
    /** Header controls, after the title. */
    actions?: Snippet;
    footer?: Snippet;
    children?: Snippet;
  };
  const {
    title,
    eyebrow,
    illustration,
    variant = "solid",
    padding = "md",
    actions,
    footer,
    class: className,
    children,
    ...rest
  }: PanelProps = $props();

  const id = $props.id();
</script>

<section
  aria-labelledby={title ? `${id}-title` : undefined}
  class={[
    "flex flex-col border chamfer",
    {
      ivory: "overflow-hidden rounded-tl-[14px] rounded-br-[14px] border-[#142e40]",
      solid: "rounded-tl-cut-lg rounded-br-cut-lg border-line bg-surface",
      glass: "rounded-tl-cut-lg rounded-br-cut-lg border-line bg-surface/80 backdrop-blur-md",
      inset: "rounded-tl-cut-md rounded-br-cut-md border-line bg-surface-sunken",
    }[variant],
    className,
  ]}
  {...rest}
>
  {#if title && (illustration || eyebrow)}
    <header class="mast">
      <div class="relative z-10">
        {#if eyebrow}<small>{eyebrow}</small>{/if}
        <h2 id="{id}-title">{title}</h2>
      </div>
      {#if illustration}<div class="art" aria-hidden="true">{@render illustration()}</div>{/if}
      {#if actions}<div class="relative flex items-center gap-1">{@render actions()}</div>{/if}
    </header>
  {:else if title || actions}
    <header class="flex min-h-10 items-center gap-2 border-b-2 border-amber bg-navy py-1 pr-1.5 pl-3 text-ivory">
      {#if title}
        <h2 id="{id}-title" class="font-display text-base font-bold tracking-wider text-ivory uppercase">
          {title}
        </h2>
      {/if}
      {#if actions}
        <div class="ml-auto flex items-center gap-1">{@render actions()}</div>
      {/if}
    </header>
  {/if}
  <div class:ivory={variant === "ivory"} class={["grow", { none: "", sm: "p-2", md: "p-3" }[padding]]}>
    {@render children?.()}
  </div>
  {#if footer}
    <footer class:navy={variant === "ivory"} class="flex items-center gap-2 border-t border-line px-3 py-2">
      {@render footer()}
    </footer>
  {/if}
</section>

<style>
  .mast {
    position: relative;
    display: flex;
    align-items: center;
    font: 600 16px/1.15 var(--font-display);
    overflow: hidden;
    min-height: 56px;
    padding: 4px 12px;
    justify-content: space-between;
    background:
      radial-gradient(circle at 72% 96%, #ffe4a8 0 15%, transparent 15.5%),
      linear-gradient(112deg, #112f43 34%, #48808a 78%, #f0be7a);
    color: var(--color-ivory);
    border-bottom: 3px solid var(--color-amber);
  }
  .art {
    position: absolute;
    right: 43px;
    bottom: -23px;
    transform: scale(0.84);
  }

  .mast :is(small, h2) {
    text-transform: uppercase;
    letter-spacing: 0.055em;
    font-weight: 700;
  }
  .mast small {
    font-size: 12px;
    color: #ffd080;
  }
  .mast h2 {
    font-size: 23px;
  }

  .ivory {
    background: linear-gradient(112deg, #fff9eb, #f5e8ca);
    color: #16364b;
  }
  .navy {
    background: #17384b;
    color: #fff4d8;
    padding: 7px 12px;
    gap: 6px;
    border-color: #436173;
    --color-surface-raised: #fff2d6;
    --color-surface-overlay: #ffca76;
    --color-fg: #153449;
    --color-line-strong: transparent;
    --color-fg-muted: #fff2d6;
  }
</style>
