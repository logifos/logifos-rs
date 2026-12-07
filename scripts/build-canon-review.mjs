// Builds the visible-review set under corpus/canon/review/: an index page and
// one page per corpus part. Every shared case pairs logifos's render (one
// column per grading font) with each reference renderer's artifact for the
// same input, inlined so a page opens standalone in a browser; a column too
// large to open on a page links its file instead. Run
// `cargo run -p logifos-corpus -- --canon <renderer>` first: it writes
// logifos's renders under canon/logifos/<font>/.
import { existsSync, readFileSync, readdirSync, mkdirSync, writeFileSync, unlinkSync } from 'node:fs';
import { join } from 'node:path';

const MARKER = '<!-- logifos canon review set -->';
// A page holds at most this many cases and this much text: every column
// inlines an SVG.
const PAGE_CASES = 150;
const PAGE_BYTES = 16 * 1024 * 1024;
// A column above this is linked, not inlined.
const COLUMN_BYTES = 4 * 1024 * 1024;

const root = new URL('../', import.meta.url).pathname;
const canon = join(root, 'corpus/canon');
const review = join(canon, 'review');

const renderers = readdirSync(canon, { withFileTypes: true })
  .filter((e) => e.isDirectory() && e.name !== 'logifos' && e.name !== 'review')
  .map((e) => e.name)
  .filter((name) => existsSync(join(canon, `${name}.json`)))
  .sort();

const fonts = readdirSync(join(canon, 'logifos'), { withFileTypes: true })
  .filter((e) => e.isDirectory())
  .map((e) => e.name);
if (!fonts.length) throw new Error('no logifos renders: run cargo run -p logifos-corpus -- --canon <renderer>');

// logifos's renders, one column per grading font; a case appears in every
// font that rendered it.
const ours = new Map();
for (const font of fonts) {
  const names = readdirSync(join(canon, 'logifos', font)).filter((f) => f.endsWith('.svg')).sort();
  for (const name of names) {
    if (!ours.has(name)) ours.set(name, []);
    ours.get(name).push([font, readFileSync(join(canon, 'logifos', font, name), 'utf8')]);
  }
}

const escape = (text) => text.replace(/[<>&]/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;' }[c]));
const megabytes = (text) => `${Math.round(text.length / 1e6)} MB`;
const artifact = (corpus, name) => name.replace(/\.svg$/, '').replaceAll('__', '/').slice(corpus.length + 1);

const byCorpus = new Map();
for (const [name, renders] of [...ours.entries()].sort(([a], [b]) => a.localeCompare(b))) {
  const corpus = name.split('__')[0];
  if (!byCorpus.has(corpus)) byCorpus.set(corpus, []);
  byCorpus.get(corpus).push([name, renders]);
}

// A column is inlined, unless it is too large to open on a page: then it
// links its file instead.
function column(label, svg, file) {
  if (svg.length > COLUMN_BYTES) {
    // Each segment is encoded on its own: a case id may carry a `#`, which
    // a URL would cut at.
    const href = file.split('/').map(encodeURIComponent).join('/');
    return `<figure class="elided"><figcaption>${escape(label)}</figcaption><pre>elided, ${megabytes(svg)}: <a href="${href}">${escape(file)}</a></pre></figure>`;
  }
  return `<figure><figcaption>${escape(label)}</figcaption>${svg}</figure>`;
}

function section(corpus, name, renders) {
  const columns = renders.map(
    ([font, svg]) => column(`logifos, ${font}`, svg, `../logifos/${font}/${name}`),
  );
  for (const renderer of renderers) {
    const svg = join(canon, renderer, name);
    const error = join(canon, renderer, `${name.slice(0, -4)}.error`);
    if (existsSync(svg)) {
      columns.push(column(renderer, readFileSync(svg, 'utf8'), `../${renderer}/${name}`));
    } else if (existsSync(error)) {
      columns.push(
        `<figure class="error"><figcaption>${renderer}</figcaption><pre>${escape(readFileSync(error, 'utf8'))}</pre></figure>`,
      );
    }
  }
  return `<section><h2>${escape(artifact(corpus, name))}</h2><div class="row">${columns.join('')}</div></section>`;
}

function page(title, back, body) {
  return `${MARKER}
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>${escape(title)}</title>
<style>
body { font-family: system-ui, sans-serif; margin: 2rem; }
h1 { font-size: 1.4rem; }
nav a, p.back a { margin-right: 1rem; }
section { border-top: 1px solid #ddd; padding: 1rem 0; }
h2 { font-size: 0.85rem; font-family: monospace; font-weight: normal; }
.row { display: flex; gap: 2rem; align-items: flex-start; flex-wrap: wrap; }
figure { margin: 0; }
figcaption { font-size: 0.75rem; color: #555; margin-bottom: 0.25rem; }
figure svg { max-width: 320px; max-height: 160px; }
figure.error pre { font-size: 0.7rem; color: #a00; max-width: 320px; white-space: pre-wrap; }
figure.elided pre { font-size: 0.7rem; color: #555; max-width: 480px; white-space: pre-wrap; }
</style>
</head>
<body>
<h1>${escape(title)}</h1>
${back ? '<p class="back"><a href="index.html">Back to the index</a></p>' : ''}
${body}
</body>
</html>
`;
}

mkdirSync(review, { recursive: true });
const written = new Set();
const links = [];
for (const [corpus, cases] of [...byCorpus.entries()].sort(([a], [b]) => a.localeCompare(b))) {
  const sections = cases.map(([name, renders]) => section(corpus, name, renders));
  // A part is packed up to PAGE_CASES cases and PAGE_BYTES of text; a case
  // above the cap gets a page of its own, and the index shows its size.
  const parts = [];
  let current = [];
  let size = 0;
  sections.forEach((html, at) => {
    if (current.length && (current.length === PAGE_CASES || size + html.length > PAGE_BYTES)) {
      parts.push(current);
      current = [];
      size = 0;
    }
    current.push(at);
    size += html.length;
  });
  if (current.length) parts.push(current);
  const pages = parts.map((part, index) => {
    const body = part.map((at) => sections[at]).join('\n');
    const file = parts.length === 1 ? `${corpus}.html` : `${corpus}-${index + 1}.html`;
    const title = `Logifos canon review: ${corpus}, cases ${part[0] + 1} to ${part.at(-1) + 1} of ${cases.length}`;
    writeFileSync(join(review, file), page(title, true, body));
    written.add(file);
    return `<a href="${file}">${index + 1}</a>${body.length > PAGE_BYTES ? ` (${megabytes(body)})` : ''}`;
  });
  links.push(`<li>${corpus}: ${cases.length} cases (${pages.join(' ')})</li>`);
}

const title = `Logifos canon review set: ${ours.size} cases, fonts ${fonts.join(', ')}, renderers ${renderers.join(', ')}`;
writeFileSync(
  join(review, 'index.html'),
  page(
    title,
    false,
    `<nav><ul>\n${links.join('\n')}\n</ul></nav>`,
  ),
);
written.add('index.html');

// A regrouped set leaves no stale page behind: only pages carrying this
// builder's marker are removed, never a hand-written one.
for (const name of readdirSync(review)) {
  if (written.has(name) || !name.endsWith('.html')) continue;
  if (readFileSync(join(review, name), 'utf8').startsWith(MARKER)) {
    unlinkSync(join(review, name));
  }
}
console.log(`review set: ${ours.size} cases, fonts ${fonts.join(', ')}, renderers ${renderers.join(', ')}, ${written.size} pages`);
