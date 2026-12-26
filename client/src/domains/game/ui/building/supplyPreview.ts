import type { Attachment } from "svelte/attachments";

/** Show on the map what a node carrying supply this many points on would add, or stop with `null`. */
export type PreviewSupply = (range: number | null) => void;

/**
 * Has an order that would carry supply on show how far while it is pointed at or focused: before it is
 * given, rather than after. Nothing for an order that would not.
 */
export const previewsSupply = (
  range: number | null | undefined,
  onPreview: PreviewSupply | undefined,
): Attachment<HTMLElement> | undefined => {
  if (range === null || range === undefined || !onPreview) {
    return undefined;
  }
  return (node) => {
    let shown = false;
    // Told once what is under way is done, and in order: an order given takes its button away, and the browser
    // says it lost the focus right as Svelte removes it, when no state may change.
    const tell = (told: number | null) => queueMicrotask(() => onPreview(told));
    const show = () => {
      shown = true;
      tell(range);
    };
    const hide = () => {
      if (shown) {
        shown = false;
        tell(null);
      }
    };
    node.addEventListener("pointerenter", show);
    node.addEventListener("pointerleave", hide);
    node.addEventListener("focusin", show);
    node.addEventListener("focusout", hide);
    return () => {
      node.removeEventListener("pointerenter", show);
      node.removeEventListener("pointerleave", hide);
      node.removeEventListener("focusin", show);
      node.removeEventListener("focusout", hide);
      // taken away with the pointer still on it
      hide();
    };
  };
};
