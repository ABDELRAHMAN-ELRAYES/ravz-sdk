const { getDefaultConfig } = require('expo/metro-config');

const config = getDefaultConfig(__dirname);

// Enable package.json `exports` field resolution to fix Metro's
// "invalid package.json configuration" warning and ThemeContext.js resolution failure
// that surfaces during hot-reload incremental bundling.
config.resolver.unstable_enablePackageExports = true;

module.exports = config;
