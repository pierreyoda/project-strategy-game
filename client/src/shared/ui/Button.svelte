<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";

  type ButtonProps = HTMLButtonAttributes & {
    variant?: "primary" | "secondary" | "ghost" | "danger" | "close";
    size?: "sm" | "md" | "lg";
    /** Leading icon. Without children, the button is a square icon button: give it an `aria-label`. */
    icon?: IconName;
    children?: Snippet;
  };
  const {
    variant = "secondary",
    size = "md",
    icon,
    type = "button",
    class: className,
    children,
    ...rest
  }: ButtonProps = $props();
</script>

<button
  {type}
  class={[
    "inline-flex shrink-0 items-center justify-center gap-2 border",
    variant !== "close" && "rounded-tl-cut-lg rounded-br-cut-lg chamfer",
    "font-display font-bold tracking-wider whitespace-nowrap uppercase transition-colors select-none",
    "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent",
    "disabled:cursor-not-allowed disabled:opacity-60 disabled:grayscale motion-reduce:transition-none",
    {
      close:
        "rounded-none border-transparent bg-[#102d40aa] text-ivory enabled:hover:bg-navy enabled:active:text-amber",
      primary: "border-amber bg-amber text-ink enabled:hover:brightness-110 enabled:active:brightness-95",
      secondary:
        "border-line-strong bg-surface-raised text-fg enabled:hover:border-accent/60 enabled:hover:bg-surface-overlay enabled:active:bg-surface aria-pressed:border-accent aria-pressed:text-accent",
      ghost:
        "border-transparent text-fg-muted enabled:hover:bg-surface-raised enabled:hover:text-fg aria-pressed:bg-surface-raised aria-pressed:text-accent",
      danger:
        "border-danger-fill bg-danger-fill text-white enabled:hover:border-danger-fill-hover enabled:hover:bg-danger-fill-hover",
    }[variant],
    variant === "close" && !children
      ? "size-[26px]"
      : {
          sm: ["h-7 text-[13px]", children ? "px-2.5" : "w-7"],
          md: ["h-10 text-base", children ? "px-4" : "w-10"],
          lg: ["h-12 text-lg", children ? "px-5" : "w-12"],
        }[size],

    className,
  ]}
  {...rest}
>
  {#if icon}
    <Icon name={icon} {size} />
  {/if}
  {@render children?.()}
</button>
