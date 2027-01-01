import { addons } from "storybook/manager-api";

import theme from "./theme";

addons.setConfig({
  theme: {
    ...theme,
    brandTitle: "Asterra",
    brandUrl: "./?path=/story/foundations-ivory--field-guide",
    brandTarget: "_self",
    fontBase: '"Barlow", sans-serif',
    appBorderRadius: 2,
    barSelectedColor: "#ffbf69",
    barTextColor: "#fff4db",
    barHoverColor: "#76deed",
    inputBg: "#0d2537",
    inputTextColor: "#fff4db",
    inputBorder: "#456173",
    inputBorderRadius: 3,
  },
});
