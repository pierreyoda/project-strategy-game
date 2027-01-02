<script lang="ts" module>
  export const iconSizes = { xs: 12, sm: 14, md: 16, lg: 20, xl: 24 };
</script>

<script lang="ts">
  import type { LucideProps } from "@lucide/svelte";

  import { resourceGlyphs } from "./resourceGlyphs";
  import { icons, type IconName } from "./icons";

  type IconProps = Omit<LucideProps, "size"> & {
    name: IconName;
    glyph?: boolean;
    /** Place a resource glyph on an ivory tile without changing inline icons. */
    framed?: boolean;
    size?: keyof typeof iconSizes;
    /** Accessible name. Without one, the icon is decorative and hidden from assistive technologies. */
    label?: string;
  };
  const { name, framed = false, glyph = false, size = "md", label, ...rest }: IconProps = $props();

  const Drawing = $derived(icons[name]);
  const path = $derived(glyph && name in resourceGlyphs ? resourceGlyphs[name as keyof typeof resourceGlyphs] : null);
</script>

<!-- Colored by `currentColor`: set a `text-*` class on the icon or its parent. -->
{#snippet drawing()}
  {#if path}
    <svg
      viewBox="-2 -2 28 28"
      width={iconSizes[size]}
      height={iconSizes[size]}
      fill="currentColor"
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      {...rest}
    >
      <path fill-rule="evenodd" d={path} />
    </svg>
  {:else}
    <Drawing
      size={iconSizes[size]}
      strokeWidth={1.75}
      role={label ? "img" : undefined}
      aria-label={label}
      aria-hidden={label ? undefined : true}
      {...rest}
    />
  {/if}
{/snippet}
{#if framed}
  <span
    class="ivory inline-grid size-[27px] shrink-0 place-items-center rounded-tl-[7px] rounded-br-[7px] bg-[#f1e7ce] shadow-[inset_0_0_0_1px_#172e4126] chamfer"
    style:color={path ? "var(--color-resource-" + name + ",currentColor)" : undefined}
  >
    {@render drawing()}
  </span>
{:else}
  {@render drawing()}
{/if}
