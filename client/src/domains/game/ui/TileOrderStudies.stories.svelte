<script module lang="ts">
  import { defineMeta } from "@storybook/addon-svelte-csf";
  import LandfallInspection from "./LandfallInspection.svelte";
  const { Story } = defineMeta({
    title: "Game/Tile Details and Orders/On the map",
    parameters: { layout: "fullscreen" },
  });
  // Reveal each new selection in the study, leaving the in-game disclosure untouched.
  function reveal(root: HTMLElement) {
    let current: HTMLDetailsElement | null = null;
    let collapsed = false;
    function remember(event: MouseEvent) {
      if (event.target instanceof Element && event.target.closest(".orders > summary")) {
        collapsed = current?.open ?? false;
      }
    }
    root.addEventListener("click", remember, true);
    function show() {
      const orders = root.querySelector<HTMLDetailsElement>(".orders");
      if (!orders || (orders === current && (orders.open || collapsed))) return;
      collapsed = false;
      current = orders;
      orders.open = true;
      const pane = orders.closest(".scroller");
      if (pane) pane.scrollTop += orders.getBoundingClientRect().top - pane.getBoundingClientRect().top;
    }
    const observer = new MutationObserver(show);
    observer.observe(root, { childList: true, subtree: true, attributeFilter: ["open"] });
    show();
    return () => {
      observer.disconnect();
      root.removeEventListener("click", remember, true);
    };
  }
</script>

<Story name="Landfall" asChild><div {@attach reveal}><LandfallInspection page="districts" /></div></Story>
