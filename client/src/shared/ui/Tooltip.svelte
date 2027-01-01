<script lang="ts">
  import { autoUpdate, computePosition, flip, offset, shift, type Placement } from "@floating-ui/dom";
  import type { Snippet } from "svelte";

  type TooltipProps = {
    title?: string;
    /** Plain text, or a snippet for rich content such as a breakdown of numbers. */
    content?: string | Snippet;
    /** Keyboard shortcut of the action, shown next to the title. */
    hotkey?: string;
    placement?: Placement;
    /** Hovering delay before showing up, in milliseconds. Keyboard focus shows it right away. */
    delay?: number;
    open?: boolean;
    /** Whether there is something to act on in it: it stays while the pointer or the focus is on it. */
    interactive?: boolean;
    /** Whether the wrapper takes the keyboard's focus, for a described control that is disabled and cannot. */
    focusable?: boolean;
    /** Of the wrapper, which stands for the element in the layout around it. */
    class?: string;
    /** The element described by the tooltip, which never shows with nothing to say of it. */
    children: Snippet;
  };
  let {
    title,
    content,
    hotkey,
    placement = "top",
    delay = 400,
    open = $bindable(false),
    interactive = false,
    focusable = false,
    class: className,
    children,
  }: TooltipProps = $props();

  /** How long an interactive tooltip waits for the pointer on its way over, in milliseconds. */
  const GRACE = 200;

  const id = $props.id();
  let anchor: HTMLSpanElement;
  let tooltip: HTMLDivElement;
  let timeout: ReturnType<typeof setTimeout> | undefined;
  const telling = $derived(Boolean(title || hotkey || content));

  function show(after: number) {
    clearTimeout(timeout);
    timeout = setTimeout(() => (open = true), after);
  }

  function hide() {
    clearTimeout(timeout);
    open = false;
  }

  function leave() {
    if (interactive) {
      clearTimeout(timeout);
      timeout = setTimeout(hide, GRACE);
    } else {
      hide();
    }
  }

  function blurred({ relatedTarget }: FocusEvent) {
    const within = relatedTarget instanceof Node && [anchor, tooltip].some((part) => part.contains(relatedTarget));
    if (!interactive || !(within || tooltip.matches(":hover"))) {
      hide();
    }
  }

  /** Give the focus to the described element: where to go once done with an interactive tooltip. */
  export const focusDescribed = () => {
    if (anchor.firstElementChild instanceof HTMLElement) {
      anchor.firstElementChild.focus();
    }
  };

  $effect(() => () => clearTimeout(timeout));

  $effect(() => {
    const described = focusable ? anchor : anchor.firstElementChild;
    if (!telling || !described) {
      return;
    }
    described.setAttribute("aria-describedby", id);
    return () => described.removeAttribute("aria-describedby");
  });

  // a popover renders in the top layer, out of reach of any parent's overflow clipping and stacking context
  $effect(() => {
    if (!open || !telling) {
      return;
    }
    tooltip.showPopover();
    const stopUpdates = autoUpdate(anchor, tooltip, async () => {
      const { x, y } = await computePosition(anchor, tooltip, {
        placement,
        strategy: "fixed",
        middleware: [offset(8), flip(), shift({ padding: 8 })],
      });
      tooltip.style.left = `${x}px`;
      tooltip.style.top = `${y}px`;
    });
    return () => {
      stopUpdates();
      tooltip.hidePopover();
    };
  });
</script>

<svelte:window onkeydown={(event) => event.key === "Escape" && hide()} />

<!--
  Listening on a wrapper also catches hovering disabled controls, to explain why they are.
  It only reacts to hovering and focus: the described element stays the interactive one.
-->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<span
  bind:this={anchor}
  role={focusable ? "group" : undefined}
  tabindex={focusable ? 0 : undefined}
  class={[
    "inline-flex",
    focusable && "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent",
    className,
  ]}
  onpointerenter={() => show(delay)}
  onpointerleave={leave}
  onfocusin={() => show(0)}
  onfocusout={blurred}
>
  {@render children()}
</span>

<div
  bind:this={tooltip}
  {id}
  popover="manual"
  style:border-color="var(--tooltip-border, var(--color-line-strong))"
  style:border-top-color="var(--tooltip-border, var(--color-amber))"
  class:hint={!interactive}
  role={interactive ? "group" : "tooltip"}
  onpointerenter={interactive ? () => show(0) : undefined}
  onpointerleave={interactive ? leave : undefined}
  onfocusin={interactive ? () => show(0) : undefined}
  onfocusout={interactive ? blurred : undefined}
  class={[
    "fixed top-0 left-0 m-0 w-max max-w-72 rounded-tl-cut-md rounded-br-cut-md border border-t-2 border-line-strong border-t-amber chamfer",
    "bg-surface-overlay px-3 py-2 text-sm text-fg-muted shadow-overlay",
    "transition-opacity duration-150 motion-reduce:transition-none starting:open:opacity-0",
  ]}
>
  {#if title || hotkey}
    <div class="mb-1 flex items-center justify-between gap-4">
      {#if title}
        <span class="font-display font-bold tracking-wider text-accent uppercase">{title}</span>
      {/if}
      {#if hotkey}
        <kbd
          class="rounded-sm border border-line-strong bg-surface-raised px-1.5 font-display text-2xs font-semibold text-fg-muted"
        >
          {hotkey}
        </kbd>
      {/if}
    </div>
  {/if}
  {#if typeof content === "string"}
    <p>{content}</p>
  {:else if content}
    {@render content()}
  {/if}
</div>

<style>
  .hint {
    --tooltip-border: #ffc675;
    --color-accent: #ffcb76;
    background: #102c40;
    color: #fff3da;
    border-width: 1px 1px 1px 4px;
    font: 500 14px/1.35 var(--font-sans);
  }
</style>
