<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";

  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  type BadgeProps = HTMLAttributes<HTMLSpanElement> & {
    tone?: "neutral" | "accent" | "success" | "warning" | "danger";
    variant?: "soft" | "solid" | "outline";
    size?: "sm" | "md";
    icon?: IconName;
    children?: Snippet;
  };
  const {
    tone = "neutral",
    variant = "solid",
    size = "md",
    icon,
    class: className,
    children,
    ...rest
  }: BadgeProps = $props();

  // spelled out in full for Tailwind CSS to find them
  const tones = {
    soft: {
      neutral: "bg-fg/10 text-fg-muted",
      accent: "bg-accent/15 text-accent",
      success: "bg-success/15 text-success",
      warning: "bg-warning/15 text-warning",
      danger: "bg-danger/15 text-danger",
    },
    solid: {
      neutral: "bg-fg-muted text-on-accent",
      accent: "bg-accent text-on-accent",
      success: "bg-[#136155] text-[#edfff0]",
      warning: "bg-[#ffcb76] text-[#253140]",
      danger: "bg-[#a13b30] text-[#fff4e0]",
    },
    outline: {
      neutral: "border-line-strong text-fg-muted",
      accent: "border-accent/60 text-accent",
      success: "border-success/60 text-success",
      warning: "border-warning/60 text-warning",
      danger: "border-danger/60 text-danger",
    },
  };
</script>

<span
  class={[
    "inline-flex items-center justify-center gap-1 rounded-tl-[5px] rounded-br-[5px] border border-transparent font-display font-bold tracking-[0.045em] whitespace-nowrap uppercase tabular-nums chamfer",
    { sm: "h-4 px-2 text-2xs", md: "h-5 min-w-9 px-[7px] text-[13px]" }[size],
    tones[variant][tone],
    className,
  ]}
  {...rest}
>
  {#if icon}
    <Icon name={icon} size="xs" />
  {/if}
  {@render children?.()}
</span>
