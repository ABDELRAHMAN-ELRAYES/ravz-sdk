import { createTheme, darkTheme, lightTheme } from '@ravz/react';

export const tallyWebLightTheme = createTheme(lightTheme, {
  colors: { accent: '#0F766E' },
  radii: { md: 10 },
});

export const tallyWebDarkTheme = createTheme(darkTheme, {
  colors: { accent: '#2DD4BF' },
  radii: { md: 10 },
});
