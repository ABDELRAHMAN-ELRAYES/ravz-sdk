import { createTheme, darkTheme, lightTheme } from '@ravz/react-native';

export const tallyLightTheme = createTheme(lightTheme, {
  colors: { accent: '#0F766E' },
  radii: { md: 10 },
});

export const tallyDarkTheme = createTheme(darkTheme, {
  colors: { accent: '#2DD4BF' },
  radii: { md: 10 },
});
