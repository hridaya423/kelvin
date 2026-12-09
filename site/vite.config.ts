import { readFileSync } from 'node:fs';
import { defineConfig, loadEnv, type Plugin } from 'vite';
import { staticContent } from './static-content';

const TODAY = new Date().toISOString().slice(0, 10);

const escapeAttr = (s: string) =>
  s.replace(/&/g, '&amp;').replace(/"/g, '&quot;').replace(/</g, '&lt;');

function copyMeta(): Plugin {
  return {
    name: 'kelvin-copy-meta',
    transformIndexHtml(html, ctx) {
      const { meta } = JSON.parse(readFileSync('src/content/copy.json', 'utf8'));
      const display = Object.keys(ctx.bundle ?? {}).find((f) => /schibsted-grotesk-latin-wght-normal.*\.woff2$/.test(f));
      return {
        html: html
          .replaceAll('{{title}}', escapeAttr(meta.title))
          .replaceAll('{{description}}', escapeAttr(meta.description))
          .replaceAll('{{og_description}}', escapeAttr(meta.og_description))
          .replaceAll('{{date}}', TODAY),
        tags: display
          ? [{ tag: 'link', attrs: { rel: 'preload', as: 'font', type: 'font/woff2', href: `/${display}`, crossorigin: '' }, injectTo: 'head' }]
          : [],
      };
    },
  };
}

function crawlFiles(): Plugin {
  let env: Record<string, string> = {};
  return {
    name: 'kelvin-crawl-files',
    apply: 'build',
    configResolved(config) {
      env = loadEnv(config.mode, config.root, 'VITE_');
    },
    generateBundle() {
      for (const fileName of ['robots.txt', 'sitemap.xml', 'llms.txt', 'llms-full.txt']) {
        const source = readFileSync(`seo/${fileName}`, 'utf8')
          .replaceAll('{{SITE_URL}}', env.VITE_SITE_URL)
          .replaceAll('{{VERSION}}', env.VITE_KELVIN_VERSION)
          .replaceAll('{{DATE}}', TODAY);
        this.emitFile({ type: 'asset', fileName, source });
      }
    },
  };
}

export default defineConfig({
  plugins: [copyMeta(), staticContent(), crawlFiles()],
  build: { target: 'es2022' },
});
