// Renders every reference-corpus manifest case through the pinned MathJax
// into corpus/canon/mathjax/<flattened id>.svg, recording per-case render
// errors as .error sidecars. Deterministic: pinned package, sorted cases,
// no timestamps. The directory is this run's outcomes exactly: a case's
// stale sidecar of the other kind is removed, and a file left by an older
// run that this run did not write is pruned.
//
//   node scripts/render-canon-mathjax.mjs [corpus]
//   node scripts/render-canon-mathjax.mjs --font mathjax-stix2 [--only corpus]
//
// The default font is MathJax's own (mathjax-newcm) into corpus/canon/mathjax/.
// `--font mathjax-stix2` renders with the @mathjax/mathjax-stix2-font package
// (the STIX Two Math face, the same design as the stix-two-math grading font
// logifos renders with) into corpus/canon/mathjax-stix2/, for the same-font
// conformance comparison. MathJax's SVG output relies on its SVG stylesheet
// (`mathjax.svgStylesheet()`): table frames and rules are stroke-less rects
// and lines whose stroke width, fill and dash pattern come from that
// stylesheet, which a standalone rasterizer otherwise does not see (frames
// fill solid black and dashed rules draw solid). The stylesheet is written
// beside the artifacts as `mjx-stylesheet.css` and applied by the
// conformance rasterizer, so the artifacts keep MathJax's emitted bytes for
// the byte-size ratio.
import { createRequire } from 'node:module';
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { readdirSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';

const root = new URL('../', import.meta.url).pathname;
const canon = join(root, 'corpus/canon');
const require = createRequire(join(canon, 'mathjax-env/node_modules/mathjax/package.json'));
const mathjaxModule = require('mathjax');

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const flat = (id) => id.replaceAll('/', '__');
const args = {};
const positional = [];
for (let index = 0; index < process.argv.length - 2; index += 1) {
  const arg = process.argv[index + 2];
  if (arg.startsWith('--')) {
    const next = process.argv[index + 3];
    args[arg.slice(2)] = next !== undefined && !next.startsWith('--') ? ((index += 1), next) : true;
  } else {
    positional.push(arg);
  }
}
const font = args.font ?? 'mathjax-newcm';
const outputDir = join(canon, font === 'mathjax-newcm' ? 'mathjax' : font);

const startup = await new Promise((resolve, reject) => {
  mathjaxModule.init({
    output: { font },
    loader: { load: ['adaptors/liteDOM', 'input/mml', 'input/mml/entities', 'output/svg'] },
    startup: { typeset: false },
  }).then(() => resolve(mathjaxModule.startup)).catch(reject);
});
const stylesheetHtml = startup.adaptor.outerHTML(mathjaxModule.svgStylesheet());
const stylesheetCss = stylesheetHtml
  .replace(/^<style[^>]*>/, '')
  .replace(/<\/style>$/, '');

const corporaRoot = join(root, 'corpus/reference');
const only = args.only ?? positional[0];
const corpora = readdirSync(corporaRoot, { withFileTypes: true })
  .filter((e) => e.isDirectory())
  .map((e) => e.name)
  .filter((name) => !only || name === only)
  .sort();

mkdirSync(outputDir, { recursive: true });
let rendered = 0;
let errored = 0;
const written = new Set();
for (const corpus of corpora) {
  const manifest = JSON.parse(readFileSync(join(corporaRoot, corpus, 'manifest.json'), 'utf8'));
  for (const item of manifest.cases ?? []) {
    const bytes = readFileSync(join(corporaRoot, corpus, item.path));
    if (sha256(bytes) !== item.sha256) throw new Error(`${corpus}/${item.id}: corpus hash mismatch`);
    if (item.input_kind !== 'mathml') continue;
    // liteDOM treats an XML declaration as a second root; the canon
    // renders the MathML content, so the prolog is stripped up front.
    const source = bytes.toString('utf8').replace(/^\s*<\?xml[^?]*\?>/, '').trim();
    const key = `${corpus}__${flat(item.id)}`;
    let svg = null;
    try {
      const node = startup.document.convert(source);
      svg = startup.adaptor.outerHTML(node);
    } catch (error) {
      errored += 1;
      writeFileSync(join(outputDir, `${key}.error`), String(error.message ?? error) + '\n');
      rmSync(join(outputDir, `${key}.svg`), { force: true });
      written.add(`${key}.error`);
      continue;
    }
    rendered += 1;
    writeFileSync(join(outputDir, `${key}.svg`), svg);
    rmSync(join(outputDir, `${key}.error`), { force: true });
    written.add(`${key}.svg`);
  }
}
const stylesheetName = 'mjx-stylesheet.css';
writeFileSync(join(outputDir, stylesheetName), stylesheetCss);
written.add(stylesheetName);
for (const name of readdirSync(outputDir)) {
  if (!written.has(name)) rmSync(join(outputDir, name), { force: true });
}
console.log(`rendered ${rendered}, errored ${errored}`);
