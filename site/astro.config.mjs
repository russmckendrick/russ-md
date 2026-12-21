import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://russ.md',
  devToolbar: { enabled: false },
  build: { format: 'file' },
  trailingSlash: 'never',
  compressHTML: false,
});
