/** Build the staff-map counters. The renderer draws the company row at y=835. */
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import sharp from "sharp";
import { cssColor, ownerColor, nationCssColor } from "../../src/domains/game/nations.ts";
const out = process.argv[2] || fileURLToPath(new URL("./svg", import.meta.url));
const active = "A";
const kinds = ["infantry", "mountaineer", "motorized", "recon", "light_tank", "heavy_tank"];
const previewWidth = 10 + kinds.length * 290;
const navy = "#0a1828",
  white = "#fffdf3";
const frame = (body) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="1110" height="1280" viewBox="0 0 1110 1280">${body}</svg>`;
const plate = (inset, cut = 54) => {
  const l = 159 + inset,
    r = 951 - inset,
    t = 329 + inset,
    b = 835 - inset;
  return `M${l + cut} ${t}H${r}V${b - cut}L${r - cut} ${b}H${l}V${t + cut}Z`;
};
function symbol(kind, stroke, width) {
  const style = `fill="none" stroke="${stroke}" stroke-width="${width}"`;
  if (kind === "bandit_band") return `<path d="M206 365L904 799M904 365L206 799M430 473H680" ${style}/>`;
  if (kind === "bandit_gun_trucks")
    return `<path d="M301 601H809M483 601V527H611L756 436" ${style}/><circle cx="414" cy="676" r="52" ${style}/><circle cx="696" cy="676" r="52" ${style}/>`;
  if (kind === "alien_swarm")
    return [386, 555, 724]
      .map((x) => `<path d="M${x} ${x === 555 ? 429 : 540}l68 87-68 87-68-87Z" ${style} stroke-linejoin="round"/>`)
      .join("");
  if (kind === "alien_brute")
    return `<path d="M318 448L385 613Q555 848 725 613L792 448M555 453L659 553L555 662L451 553Z" ${style} stroke-linejoin="round"/>`;
  if (kind === "recon") return `<path d="M206 799 L904 365" ${style}/>`;
  if (kind === "light_tank") return `<rect x="319" y="472" width="472" height="212" rx="106" ${style}/>`;
  // The reinforced armor oval has a central weight bar.
  if (kind === "heavy_tank")
    return `<rect x="277" y="458" width="556" height="240" rx="120" ${style}/><path d="M412 578H698" ${style}/>`;
  const bottom = kind === "infantry" ? 799 : 625;
  const cross = `<path d="M206 365 L904 ${bottom} M904 365 L206 ${bottom}" ${style}/>`;
  if (kind === "infantry") return cross;
  if (kind === "mountaineer") return cross + `<path d="M393 752L555 603L717 752" stroke-linejoin="round" ${style}/>`;
  return cross + [437, 673].map((x) => `<circle cx="${x}" cy="676" r="51" ${style}/>`).join("");
}
function counter(kind, variant, layer, nation) {
  const classic = variant === "A";
  const inner = plate(classic ? 46 : 78, classic ? 31 : 21);
  const sign = `<clipPath id="window"><path d="${inner}"/></clipPath>`;
  // The white mask covers only the enamel. Both the linework and the rim keep their contrast.
  const knockout = classic
    ? symbol(kind, "black", 68)
    : `<path d="${inner}" fill="black" stroke="black" stroke-width="18"/>`;
  const bevel = classic
    ? '<path d="M187 785H886L925 742V828H187Z" fill="black" opacity=".17"/><path d="M182 352H935V395H182Z" fill="black" opacity=".13"/>'
    : "";
  const paint = (color) =>
    `<mask id="paint" maskUnits="userSpaceOnUse" x="0" y="0" width="1110" height="1280"><path d="${plate(42, 32)}" fill="white"/>${bevel}${knockout}</mask><path d="${plate(42, 32)}" fill="${color}" mask="url(#paint)"/>`;
  if (layer === "mark") return frame(paint("white"));
  const base = `
 <path d="${plate(0)}" transform="translate(7 20)" fill="#040b14" opacity=".38"/>
 <path d="${plate(0)}" fill="${navy}"/>
 <path d="${plate(18, 44)}" fill="#8195a8"/>
 <path d="${plate(18, 44)}" fill="${white}" transform="translate(0 -5)"/>
 <path d="${plate(36, 34)}" fill="${navy}"/>
 ${sign}<g clip-path="url(#window)"><path d="M184 347H927V396H184Z" fill="${classic ? white : navy}"/>${symbol(kind, white, classic ? 41 : 38)}</g>`;
  return frame(base + (layer === "full" ? paint(nation) : ""));
}
mkdirSync(out, { recursive: true });
const raiders = { bandit_band: "bandits", bandit_gun_trucks: "bandits", alien_swarm: "aliens", alien_brute: "aliens" };
for (const kind of [...kinds, ...Object.keys(raiders)]) {
  const side = raiders[kind];
  const stem = side ? kind : kind + "_division";
  const color = side ? cssColor(ownerColor([{ id: 0, raiders: side }], 0)) : nationCssColor(0);
  for (const layer of ["base", "mark", "full"]) {
    const svg = counter(kind, active, layer, process.argv[3] || color);
    writeFileSync(`${out}/${stem}_${layer}.svg`, svg + "\n");
    if (layer !== "full") {
      const filename = stem + (layer === "mark" ? "_mark" : "") + ".png";
      await sharp(Buffer.from(svg))
        .png()
        .toFile(fileURLToPath(new URL("../../raw-assets/entities/units{m}{tps}/" + filename, import.meta.url)));
    }
  }
}
// Compare both treatments on terrain with illustrative company counts.
const preview = [];
let labels = "";
for (const [row, v] of ["A", "B"].entries()) {
  const y = row * 446;
  labels += `<text x="20" y="${y + 32}" fill="#55d5ed" font-size="22">${row ? "B / Dark field" : "A / Nation field"}</text>`;
  for (const [i, kind] of kinds.entries()) {
    const x = 22 + 290 * i;
    const companies = kind === "infantry" || kind === "mountaineer" ? 4 : 3;
    const dots = Array.from(
      { length: companies },
      (_, j) =>
        `<circle cx="${555 + (j - (companies - 1) / 2) * 104}" cy="835" r="46" fill="#090e14" stroke="#7095ad" stroke-width="4"/><circle cx="${555 + (j - (companies - 1) / 2) * 104}" cy="835" r="35" fill="#f6fbff"/>`,
    ).join("");
    for (const [n, size] of [254, 55, 55, 55].entries()) {
      const h = Math.round((size * 1280) / 1110);
      const left = x + (n ? 44 + (n - 1) * 60 : 0),
        top = y + (n ? 361 : 44);
      const shape = Buffer.from(frame('<path d="M555 0L1110 320V960L555 1280L0 960V320Z"/>'));
      const tile = await sharp(
        fileURLToPath(
          new URL("../../raw-assets/ground/terrains{m}/" + (n === 3 ? "ice" : "flat") + ".png", import.meta.url),
        ),
      )
        .extract({ left: (i % 3) * 80, top: 62, width: 254, height: 293 })
        .resize(size, h)
        .ensureAlpha()
        .composite([{ input: await sharp(shape).resize(size, h).png().toBuffer(), blend: "dest-in" }])
        .png()
        .toBuffer();
      preview.push({ input: tile, left, top });
      if (n === 2)
        preview.push({
          input: await sharp(fileURLToPath(new URL("../../raw-assets/features{m}{tps}/pine.png", import.meta.url)))
            .resize(size, h)
            .png()
            .toBuffer(),
          left,
          top,
        });
      const sprite = counter(kind, v, "full", nationCssColor(n === 1 ? 0 : n === 2 ? 1 : n === 3 ? 4 : 0)).replace(
        "</svg>",
        dots + "</svg>",
      );
      preview.push({ input: await sharp(Buffer.from(sprite)).resize(size, h).png().toBuffer(), left, top });
    }
    labels += `<text x="${x + 127}" y="${y + 349}" font-size="18" fill="#dbe6ee" text-anchor="middle">${kind
      .split("_")
      .map((word) => word[0].toUpperCase() + word.slice(1))
      .join(" ")} Division</text>`;
  }
}
preview.push({
  input: Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${previewWidth}" height="892"><g font-family="Helvetica" font-weight="bold">${labels}</g></svg>`,
  ),
  left: 0,
  top: 0,
});
await sharp({ create: { width: previewWidth, height: 892, channels: 3, background: "#0f161f" } })
  .composite(preview)
  .png()
  .toFile(fileURLToPath(new URL("compare.png", import.meta.url)));
