<script lang="ts">
  const letters: Record<string, [string, number]> = {
    A: ["M0 88L53 0 106 88 85 81 53 28 21 81Z", 106],
    S: ["M84 8L72 23H22L17 28V34L22 39H71L84 52V67L68 82H0L12 67H62L67 62V57L63 53H14L0 39V23L15 8Z", 84],
    T: ["M10 8H94L82 23H52V82H35V23H0Z", 94],
    E: ["M0 8H83L71 23H17V38H71L60 52H17V67H83L71 82H0Z", 83],
    R: ["M0 8H67L82 23V42L68 56H57L84 82H61L25 44H60L65 39V28L60 23H17V82H0Z", 84],
  };
  let offset = 0;
  const paths = Array.from("ASTERRA", (letter) => {
    const [d, w] = letters[letter],
      x = offset;
    offset += w + 16;
    return { letter, x, d };
  });
</script>

<svg viewBox="0 0 1600 900" role="img" aria-label="Asterra" class="pointer-events-none absolute inset-0 w-full">
  <g transform="translate(374 196)" fill="#ffc980">
    <path d="M-101 0H-26M26 0H101" stroke="#ffc980" stroke-width="1.3" />
    <path transform="scale(16)" d="M0 -1L.16 -.16L.83 0L.16 .16L0 1L-.16 .16L-.83 0L-.16 -.16Z" />
  </g>
  <g transform="translate(118 255) scale(0.69877883)" fill="#fff1d4">
    {#each paths as { letter, x, d } (x)}
      <g transform={`translate(${x} 0)`}>
        <path {d} />{#if letter === "A"}<path d="M40 69L53 49 66 69Z" fill="#ffbf69" />{/if}
      </g>
    {/each}
  </g>
</svg>
