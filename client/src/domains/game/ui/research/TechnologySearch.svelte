<script lang="ts">
  import Button from "../../../../shared/ui/Button.svelte";
  import Icon from "../../../../shared/ui/Icon.svelte";

  type TechnologySearchProps = {
    /** What is searched, `null` while nothing is: the field is a button then. */
    query: string | null;
    /** How many technologies it finds, and which of them the tree is on, from 0. */
    found: number;
    at: number;
    onQuery: (query: string) => void;
    /** Go to the next one found, or to the one before. */
    onStep: (way: 1 | -1) => void;
    onClose: () => void;
  };
  const { query, found, at, onQuery, onStep, onClose }: TechnologySearchProps = $props();

  const LABEL = "Find a technology";

  const count = $derived(!query?.trim() ? "" : found === 0 ? "Nothing found" : `${at + 1} of ${found}`);
</script>

<!-- A button, which makes room for a field: what it finds shows in the tree. -->
{#if query === null}
  <Button variant="close" icon="search" aria-label={LABEL} title={LABEL} onclick={() => onQuery("")} />
{:else}
  <div class="search ivory" role="search">
    <Icon name="search" size="md" />
    <input
      type="text"
      autocomplete="off"
      spellcheck="false"
      aria-label={LABEL}
      placeholder={LABEL}
      value={query}
      {@attach (input) => input.focus()}
      oninput={({ currentTarget }) => onQuery(currentTarget.value)}
      onkeydown={(event) => {
        if (event.key === "Enter") {
          onStep(event.shiftKey ? -1 : 1);
        }
      }}
    />
    <span role="status">{count}</span>
    <button type="button" aria-label="Close the search" onclick={onClose}><Icon name="close" size="sm" /></button>
  </div>
{/if}

<style>
  .search {
    width: 300px;
    min-width: 0;
    height: 38px;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 6px 0 10px;
    border-radius: 8px 0;
    corner-shape: bevel;
  }
  .search:focus-within {
    box-shadow: inset 0 0 0 2px var(--color-accent);
  }
  .search > :global(svg) {
    flex: none;
  }
  input {
    flex: 1;
    min-width: 0;
    font-size: 15px;
    background: none;
    outline: none;
  }
  input::placeholder {
    color: var(--color-fg-muted);
  }
  span {
    font: 700 14px/1 var(--font-display);
    white-space: nowrap;
    color: var(--color-fg-muted);
  }
  button {
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid var(--color-accent);
  }
</style>
