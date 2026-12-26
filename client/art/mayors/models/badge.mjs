const svg = (s) =>
  Buffer.from(`<svg width="720" height="828" viewBox="0 0 360 414" xmlns="http://www.w3.org/2000/svg">${s}</svg>`);
const shape = "M180 5L355 106V308L180 409L5 308V106Z";
export const sky = svg(
  `<radialGradient id="a"><stop stop-color="#478bae"/><stop offset="1" stop-color="#092b49"/></radialGradient><rect width="360" height="414" fill="url(#a)"/>` +
    Array.from(
      { length: 18 },
      (_, i) => `<path transform="rotate(${i * 20} 180 207)" d="M180 207L173 -60H187Z" fill="#ffffff0e"/>`,
    ).join(""),
);
export const mask = svg(`<path d="${shape}"/>`);
export const frame = svg(
  `<g fill="none" stroke="#88a6bf" stroke-width="4"><path d="${shape}"/><path stroke="#112f49" stroke-width="3" d="${shape}"/><path stroke="#12ebff" stroke-width="2.5" transform="translate(180 207) scale(.978) translate(-180 -207)" d="${shape}"/></g>`,
);
