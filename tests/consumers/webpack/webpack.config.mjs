import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));

export default {
  entry: './src/index.mjs',
  output: {
    path: path.join(__dirname, 'dist'),
    filename: 'bundle.mjs',
    module: true,
  },
  experiments: {
    outputModule: true,
  },
};
