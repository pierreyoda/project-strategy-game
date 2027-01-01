import { create } from "storybook/theming";

// Mirrors the design tokens of `src/index.css`.
export default create({
  base: "dark",
  brandTitle: "Asterra",
  colorPrimary: "#ffbf69",
  colorSecondary: "#76deed",
  appBg: "#102d40",
  appContentBg: "#0d2232",
  appPreviewBg: "#0d2232",
  appBorderColor: "#325165",
  barBg: "#102d40",
  textColor: "#fff4db",
  textMutedColor: "#aac4ce",
});
