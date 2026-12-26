import sharp from "sharp";
import { fileURLToPath } from "node:url";
import { extractNationMask } from "../../nation-mask.mjs";
const local = (p) => fileURLToPath(new URL(p, import.meta.url));
// Row key, title, active variant, and particle origins in the two source sheets.
const industry = [
  [
    "mine",
    "Mine",
    "B",
    {
      A: [
        [],
        [[507, 123]],
        [
          [890, 129],
          [928, 109],
        ],
      ],
      B: [
        [],
        [[529, 126]],
        [
          [914, 107],
          [954, 92],
        ],
      ],
    },
  ],
  ["solar_plant", "Solar Power Plant", "A"],
  ["water_pump", "Water Pump", "A"],
];
const energy = [
  [
    "oil_well",
    "Oil Well",
    "B",
    { A: [[[275, 135]], [[641, 136]], [[1048, 144]]], B: [[[291, 150]], [[643, 154]], [[1041, 170]]] },
  ],
  [
    "oil_plant",
    "Oil-fired Plant",
    "A",
    {
      A: [
        [[234, 431]],
        [[612, 423]],
        [
          [966, 420],
          [1016, 432],
        ],
      ],
      B: [
        [[241, 429]],
        [[600, 425]],
        [
          [856, 413],
          [931, 407],
        ],
      ],
    },
  ],
  ["uranium_mine", "Uranium Mine", "B"],
  [
    "fission_reactor",
    "Fission Reactor",
    "B",
    {
      A: [
        [[116, 1142]],
        [[432, 1133]],
        [
          [773, 1128],
          [984, 1130],
        ],
      ],
      B: [
        [[122, 1136]],
        [[438, 1123]],
        [
          [787, 1125],
          [985, 1125],
        ],
      ],
    },
  ],
];
const civic = [
  ["workshop", "Workshop", "A", { A: [[], [[622, 111]], [[1019, 82]]], B: [[], [[620, 94]], [[1029, 66]]] }],
  [
    "recycling_plant",
    "Recycling Plant",
    "B",
    {
      A: [
        [],
        [[618, 435]],
        [
          [931, 427],
          [993, 427],
        ],
      ],
      B: [
        [],
        [[590, 418]],
        [
          [932, 397],
          [992, 403],
        ],
      ],
    },
  ],
  ["farm", "Farm", "B"],
  ["habitat", "Habitat", "B"],
];
const width = 1110,
  height = 1280;
const tile = await sharp(local("../../../raw-assets/tiles/nature{m}{tps}/nature_tile_01.png"))
  .resize(245, 283, { fit: "fill" })
  .png()
  .toBuffer();

// Leave space around the silhouette by fitting its visible pixels against the four sloped hex edges.
function fit(data, crop, level) {
  const w = Math.round(width * [0.69, 0.795, 0.9][level]);
  const x = Math.round((width - w) / 2);
  let h = Math.round((w * crop.height) / crop.width);
  for (; ; h -= 5) {
    let min = 0,
      max = height - h;
    for (let i = 3; i < data.length; i += 4) {
      if (data[i] < 96) continue;
      const col = (i >> 2) % crop.width,
        row = Math.floor((i >> 2) / crop.width);
      const edge = (Math.abs(x + ((col + 0.5) * w) / crop.width - width / 2) * height) / (2 * width) + 28;
      const dy = ((row + 0.5) * h) / crop.height;
      min = Math.max(min, edge - dy);
      max = Math.min(max, height - edge - dy);
    }
    if (Math.ceil(min) <= Math.floor(max))
      return { x, y: Math.max(Math.ceil(min), Math.min(Math.floor(max), Math.round(663 - h / 2))), w, h };
  }
}
async function build(entries, prefix, rows, cutsByVariant) {
  const layers = [];
  let labels = "";
  const sheetHeight = 349 * entries.length + 23;
  for (const [side, v] of ["A", "B"].entries()) {
    const source = local(prefix + v + ".png");
    const cuts = cutsByVariant[side];
    for (const [row, [key, title, selected, origins]] of entries.entries()) {
      const top = 25 + row * 349;
      labels +=
        '<text x="' +
        (22 + side * 825) +
        '" y="' +
        (top + 14) +
        '" font-size="24" fill="#55d5ed">' +
        v +
        "  /  " +
        title +
        "</text>";
      for (let level = 0; level < 3; level++) {
        const name = key + "_" + (level + 1);
        const left = 22 + side * 825 + level * 269;
        const crop = {
          left: cuts[row][level],
          top: rows[row],
          width: cuts[row][level + 1] - cuts[row][level],
          height: rows[row + 1] - rows[row],
        };
        let region = sharp(source).extract(crop);
        // The tractor and the irrigation bed share a few columns on the A sheet.
        if (key === "farm" && v === "A" && level > 0) {
          const edge = level === 1 ? 687 : 662;
          if (level === 1) crop.width = edge - crop.left;
          else {
            crop.width += crop.left - edge;
            crop.left = edge;
          }
          const gap = 980 - crop.top;
          region = sharp(source).extract(crop);
          const mask = Buffer.from(
            `<svg xmlns="http://www.w3.org/2000/svg" width="${crop.width}" height="${crop.height}"><rect x="${level === 1 ? crop.width - 25 : 0}" y="${level === 1 ? gap : 0}" width="25" height="${level === 1 ? crop.height - gap : gap}" fill="white"/></svg>`,
          );
          region.composite([{ input: mask, blend: "dest-out" }]);
        }
        const { data, info } = await sharp(await region.png().toBuffer())
          .trim({ threshold: 24 })
          .raw()
          .toBuffer({ resolveWithObject: true });
        crop.left -= info.trimOffsetLeft;
        crop.top -= info.trimOffsetTop;
        crop.width = info.width;
        crop.height = info.height;
        const { x, y, w, h } = fit(data, crop, level);
        const raw = { width: info.width, height: info.height, channels: 4 };
        const frame = (buffer) =>
          sharp(buffer, { raw })
            .resize(w, h, { fit: "fill" })
            .extend({ left: x, top: y, right: width - w - x, bottom: height - h - y, background: "#00000000" })
            .png();
        const preview = await frame(data).toBuffer();
        layers.push(
          { input: tile, left, top: top + 27 },
          { input: await sharp(preview).resize(245, 283).png().toBuffer(), left, top: top + 27 },
        );
        labels +=
          '<text x="' +
          (left + 122) +
          '" y="' +
          (top + 331) +
          '" font-size="18" fill="#dbe6ee" text-anchor="middle">Level ' +
          (level + 1) +
          "</text>";

        if (v !== selected) continue;
        const stacks = origins?.[v][level];
        if (stacks?.length)
          console.log(
            name,
            stacks.map(([a, b]) => [
              Math.round(x + (w * (a - crop.left)) / crop.width),
              Math.round(y + (h * (b - crop.top)) / crop.height),
            ]),
          );
        const mark = extractNationMask(data);
        for (const [suffix, buffer] of [
          ["", data],
          ["_mark", mark],
        ])
          await frame(buffer).toFile(local("../../../raw-assets/entities/buildings{m}{tps}/" + name + suffix + ".png"));
      }
    }
  }
  layers.push({
    input: Buffer.from(
      '<svg xmlns="http://www.w3.org/2000/svg" width="1650" height="' +
        sheetHeight +
        '"><g font-family="Helvetica" font-weight="bold">' +
        labels +
        '</g><path d="M815 0V' +
        sheetHeight +
        ' " stroke="#405670"/></svg>',
    ),
    left: 0,
    top: 0,
  });
  await sharp({ create: { width: 1650, height: sheetHeight, channels: 3, background: "#0f161f" } })
    .composite(layers)
    .png()
    .toFile(local(prefix + "compare.png"));
}
await build(
  industry,
  "",
  [0, 410, 810, 1254],
  [
    [
      [0, 390, 795, 1254],
      [0, 380, 799, 1254],
      [0, 370, 784, 1254],
    ],
    [
      [0, 390, 805, 1254],
      [0, 390, 810, 1254],
      [0, 380, 798, 1254],
    ],
  ],
);
await build(
  energy,
  "energy-",
  [0, 380, 725, 1080, 1448],
  [
    [
      [0, 330, 690, 1086],
      [0, 320, 687, 1086],
      [0, 320, 673, 1086],
      [0, 318, 672, 1086],
    ],
    [
      [0, 355, 700, 1086],
      [0, 332, 693, 1086],
      [0, 329, 684, 1086],
      [0, 325, 682, 1086],
    ],
  ],
);
await build(
  civic,
  "civic-",
  [0, 378, 730, 1080, 1448],
  [
    [
      [0, 340, 700, 1086],
      [0, 318, 693, 1086],
      [0, 312, 675, 1086],
      [0, 315, 671, 1086],
    ],
    [
      [0, 320, 685, 1086],
      [0, 311, 675, 1086],
      [0, 315, 670, 1086],
      [0, 306, 671, 1086],
    ],
  ],
);
