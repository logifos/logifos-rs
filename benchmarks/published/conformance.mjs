#!/usr/bin/env node
// Visual conformance receipts: logifos's SVG against MathJax's for the same
// MathML, over the reference corpora (rs#263).
//
//   node benchmarks/published/conformance.mjs [--only corpus] [--font id] [--limit n] [--out results/<name>]
//
// Pairs the canon artifacts the way the canon comparison does: for each
// MathML case of a fetched corpus (its input hash checked against the
// manifest), logifos's render from corpus/canon/logifos/<font>/ and MathJax's
// from corpus/canon/mathjax/ (an .error file is MathJax's refusal; logifos
// writes an artifact only for a case it rendered). Both SVGs are rasterized
// with the pinned @resvg/resvg-js at a fixed 72 px/em (the corpus layout is
// 18 px/em; a MathJax viewBox is 1000 units/em), aligned at their viewBox
// origin, and compared as ink masks: a pixel of one mask without ink in the
// other's 1 px dilation is a disagreement, so sub-pixel placement does not
// count. Refusals of either engine stay in the denominator: a receipt is
// losses as prominent as wins.
//
// The run writes results/<date>-conformance.{json,md}.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { runInNewContext } from 'node:vm';
import { setFlagsFromString } from 'node:v8';
import { Resvg } from '@resvg/resvg-js';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..', '..');
const corporaRoot = join(root, 'corpus/reference');
const canonRoot = join(root, 'corpus/canon');
const require = createRequire(import.meta.url);
const args = Object.fromEntries(
  process.argv.slice(2).flatMap((arg, index, all) =>
    arg.startsWith('--') ? [[arg.slice(2), all[index + 1]?.startsWith('--') ? true : all[index + 1]]] : [],
  ),
);
const only = args.only;
const onlyFont = args.font;
const limit = args.limit ? Number(args.limit) : Infinity;
const out = args.out ?? `results/${new Date().toISOString().slice(0, 10)}-conformance`;

const PX_PER_EM = 72;
const LOGIFOS_LAYOUT_PX = 18; // the corpus pipeline's LayoutOptions font_size_px
const MATHJAX_UNITS_PER_EM = 1000; // MathJax SVG viewBox units per em
const DILATION_PX = 1;
const INK_ALPHA = 8; // alpha above this is ink
// A raster over this many pixels (an 8000×8000 bitmap) is not rendered: the
// corpora carry pathological documents (a crashtest with a 179-million-unit
// viewBox, the 1000-element torture test), counted as over budget, not compared.
const MAX_RASTER_PIXELS = 64_000_000;
// The comparison canvases are reused across documents (see `compare`), and
// once RSS passes this ceiling a full GC runs: the resvg pixel buffers and
// the masks are large ArrayBuffers that V8 reclaims lazily, and the sweep
// runs over tens of thousands of documents.
const RSS_GC_THRESHOLD = 512 * 1024 * 1024;
let forceGc = null;
try {
  setFlagsFromString('--expose_gc');
  forceGc = runInNewContext('gc');
} catch {
  forceGc = null;
}

// Frees the large buffers once RSS has grown: the resvg pixel buffers are
// released by napi finalizers that run on an event-loop turn, so a single
// synchronous GC is not enough — collect, yield, collect again. Without this
// the sweep grew to tens of gigabytes of resident memory.
async function collect() {
  forceGc();
  await new Promise((resolve) => setImmediate(resolve));
  forceGc();
}

const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');
const flat = (id) => id.replaceAll('/', '__');
const median = (values) => {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
};
const round = (value) => (value === null ? null : Number(value.toFixed(4)));

const workspaceVersion = () => {
  const cargo = readFileSync(join(root, 'Cargo.toml'), 'utf8');
  return /\[workspace\.package\][^\[]*?\nversion = "([^"]+)"/.exec(cargo)?.[1] ?? 'unknown';
};
const mathjaxVersion = () => JSON.parse(readFileSync(join(canonRoot, 'mathjax.json'), 'utf8')).version;
const resvgVersion = () => require('@resvg/resvg-js/package.json').version;

function corpora() {
  const listed = JSON.parse(readFileSync(join(corporaRoot, 'sources.json'), 'utf8')).sources.map((s) => s.id);
  return listed.filter((id) => !only || id === only).sort();
}

function gradingFonts() {
  const fonts = JSON.parse(readFileSync(join(root, 'corpus/fonts.json'), 'utf8')).fonts.map((f) => f.id);
  return fonts.filter((id) => !onlyFont || id === onlyFont);
}

// The MathML element names a source document uses (lowercased, namespace
// prefix dropped; <math> and <mrow> carry no construct of their own and are
// left out), and the document's leading construct: the outermost first
// element after <math> and <mrow>. The receipt's below-99 % breakdown is
// tallied from these, so every receipt shows which constructs remain.
function sourceConstructs(text) {
  const elements = new Set();
  let leading = null;
  for (const match of text.matchAll(/<([A-Za-z][\w:.-]*)(?=[\s/>])/g)) {
    const name = match[1].replace(/^.*:/, '').toLowerCase();
    if (name === 'math' || name === 'mrow') continue;
    elements.add(name);
    if (leading === null) leading = name;
  }
  return { elements: [...elements], leading };
}

function mathmlCases(corpus) {
  const manifestPath = join(corporaRoot, corpus, 'manifest.json');
  if (!existsSync(manifestPath)) throw new Error(`${corpus}: no manifest; run the canon renderers first`);
  const manifest = JSON.parse(readFileSync(manifestPath, 'utf8'));
  return (manifest.cases ?? [])
    .filter((item) => item.input_kind === 'mathml')
    .slice(0, limit)
    .map((item) => {
      const bytes = readFileSync(join(corporaRoot, corpus, item.path));
      if (sha256(bytes) !== item.sha256) throw new Error(`${corpus}/${item.id}: corpus hash mismatch`);
      return {
        corpus,
        id: item.id,
        key: `${corpus}__${flat(item.id)}`,
        constructs: sourceConstructs(bytes.toString('utf8')),
      };
    });
}

// The top-level <svg> elements of the markup: a MathJax artifact wraps its
// output in an <mjx-container>, a nested <svg> inside one (a stretched
// operator) belongs to its segment, and a multi-line document carries one
// top-level <svg> per line (between <mjx-break> spacers). A multi-segment
// document is not compared: the segments' own viewBoxes do not compose into
// one layout the engine's single SVG can be aligned against.
function svgSegments(markup) {
  const segments = [];
  let depth = 0;
  let start = -1;
  for (const match of markup.matchAll(/<svg\b[^>]*>|<\/svg>/g)) {
    if (match[0] === '</svg>') {
      depth -= 1;
      if (depth === 0 && start >= 0) {
        segments.push(markup.slice(start, match.index + match[0].length));
        start = -1;
      }
    } else {
      if (depth === 0) start = match.index;
      depth += 1;
    }
  }
  return segments;
}

// MathJax's SVG output writes a character its bundled font lacks (an
// unknown character, a mathtext variant glyph, an explicit-font mtext) as a
// <text> element for the page's fonts to measure and draw. The canon
// renderer runs MathJax on the DOM-less liteDOM adaptor, which has no text
// metrics: MathJax sizes the box from its unknown-character defaults (0.6 em
// wide, 0.95 em high per character) and the rasterizer has no page font.
// Such a document is counted as rendered and not compared (rs#338).
const TEXT_FALLBACK = /<text[\s>]/;
const NO_FONTS = { loadSystemFonts: false };

// MathJax's SVG output relies on its SVG stylesheet for table frames and
// rules (stroke width, fill, dash pattern); the canon renderer writes it
// beside each font's artifacts as `mjx-stylesheet.css`. It is injected into
// the MathJax SVG only for rasterization: the byte-size ratio stays on the
// artifacts as MathJax emitted them.
const stylesheetCache = new Map();
function mathjaxStylesheet(mathjaxFont) {
  if (stylesheetCache.has(mathjaxFont)) return stylesheetCache.get(mathjaxFont);
  const path = join(canonRoot, mathjaxFont, 'mjx-stylesheet.css');
  const stylesheet = existsSync(path) ? `<style>${readFileSync(path, 'utf8')}</style>` : '';
  stylesheetCache.set(mathjaxFont, stylesheet);
  return stylesheet;
}

function withStylesheet(svg, stylesheet) {
  if (!stylesheet) return svg;
  return svg.replace(/(<svg\b[^>]*>)/, `$1${stylesheet}`);
}

// One SVG rasterized at `scale` px per viewBox unit, sized from its viewBox
// with the viewBox origin at the bitmap's (0, 0): the alignment. A
// degenerate viewBox (a zero extent, which a layout may produce for an
// empty box) rasterizes to an empty mask.
function rasterize(svg, scale) {
  const box = /viewBox="([^"]+)"/.exec(svg);
  if (!box) throw new Error('no viewBox');
  const [, , w, h] = box[1].trim().split(/[ ,]+/).map(Number);
  if (!(w > 0) || !(h > 0)) return { width: 0, height: 0, mask: new Uint8Array(0) };
  const width = Math.max(1, Math.round(w * scale));
  const height = Math.max(1, Math.round(h * scale));
  if (width * height > MAX_RASTER_PIXELS) return null;
  const sized = svg.replace(/^<svg\b[^>]*>/, (tag) =>
    tag.replace(/\swidth="[^"]*"/, ` width="${width}"`).replace(/\sheight="[^"]*"/, ` height="${height}"`));
  // Skipping the system font scan (half a second per call) makes the run a
  // few seconds instead of hours; no compared SVG carries a <text> element,
  // so no font is loaded at all.
  let rendered;
  try {
    rendered = new Resvg(sized, {
      fitTo: { mode: 'original' },
      font: NO_FONTS,
    }).render();
  } catch {
    // MathJax's SVG output embeds HTML in a <foreignObject> for an
    // <annotation-xml> the page renders as HTML (`<mjx-html>`); the
    // rasterizer cannot parse that markup. The document is counted as
    // rendered and not compared.
    return { unparsable: true };
  }
  const pixels = rendered.pixels;
  const mask = new Uint8Array(rendered.width * rendered.height);
  for (let i = 0; i < mask.length; i += 1) mask[i] = pixels[i * 4 + 3] > INK_ALPHA ? 1 : 0;
  return { width: rendered.width, height: rendered.height, mask };
}

// The comparison canvases, reused across documents: the two ink masks, the
// two dilated masks and one intermediate. Allocating fresh full-canvas typed
// arrays per document let RSS climb to tens of gigabytes over the sweep (the
// largest rasters reach the 64 M-pixel budget); these buffers size once to
// the largest canvas and are rewritten per comparison.
const canvases = {
  a: new Uint8Array(0),
  b: new Uint8Array(0),
  nearA: new Uint8Array(0),
  nearB: new Uint8Array(0),
  temp: new Uint8Array(0),
};

function canvas(name, size) {
  if (canvases[name].length < size) canvases[name] = new Uint8Array(size);
  return canvases[name];
}

// A raster placed at the top-left of a zeroed width×height canvas.
function placeInto(raster, width, height, out) {
  out.fill(0, 0, width * height);
  for (let y = 0; y < raster.height; y += 1) {
    out.set(raster.mask.subarray(y * raster.width, (y + 1) * raster.width), y * width);
  }
}

// Square dilation of a width×height mask by `radius` pixels into `out`,
// through `temp`: a horizontal pass then a vertical pass, the same square
// neighbourhood as a direct scan.
function dilateInto(mask, width, height, radius, out, temp) {
  for (let y = 0; y < height; y += 1) {
    const row = y * width;
    for (let x = 0; x < width; x += 1) {
      let hit = 0;
      const from = Math.max(0, x - radius);
      const to = Math.min(width - 1, x + radius);
      for (let xx = from; xx <= to; xx += 1) {
        if (mask[row + xx]) {
          hit = 1;
          break;
        }
      }
      temp[row + x] = hit;
    }
  }
  for (let y = 0; y < height; y += 1) {
    const from = Math.max(0, y - radius);
    const to = Math.min(height - 1, y + radius);
    for (let x = 0; x < width; x += 1) {
      let hit = 0;
      for (let yy = from; yy <= to; yy += 1) {
        if (temp[yy * width + x]) {
          hit = 1;
          break;
        }
      }
      out[y * width + x] = hit;
    }
  }
}

// Ink agreement between logifos's SVG and MathJax's for one document.
function compare(logifosSvg, mathjaxSvg) {
  const ours = rasterize(logifosSvg, PX_PER_EM / LOGIFOS_LAYOUT_PX);
  const theirs = rasterize(mathjaxSvg, PX_PER_EM / MATHJAX_UNITS_PER_EM);
  if (ours === null || theirs === null) return { too_large: true };
  if (ours.unparsable || theirs.unparsable) return { unparsable: true };
  const width = Math.max(ours.width, theirs.width);
  const height = Math.max(ours.height, theirs.height);
  const size = width * height;
  const a = canvas('a', size);
  const b = canvas('b', size);
  const nearA = canvas('nearA', size);
  const nearB = canvas('nearB', size);
  const temp = canvas('temp', size);
  placeInto(ours, width, height, a);
  placeInto(theirs, width, height, b);
  dilateInto(a, width, height, DILATION_PX, nearA, temp);
  dilateInto(b, width, height, DILATION_PX, nearB, temp);
  let union = 0;
  let differing = 0;
  for (let i = 0; i < size; i += 1) {
    if (a[i] || b[i]) union += 1;
    if ((a[i] && !nearB[i]) || (b[i] && !nearA[i])) differing += 1;
  }
  // Blank against blank: neither mask has a pixel the other lacks, so the
  // document agrees (rs#337). A blank render against a document with ink
  // still differs on every inked pixel.
  const inkDifference = union === 0 ? 0 : differing / union;
  const ratio = (ours_, theirs_) => (theirs_ === 0 ? null : ours_ / theirs_);
  return {
    ink_difference: inkDifference,
    agreement: 1 - inkDifference,
    width_ratio: ratio(ours.width, theirs.width),
    height_ratio: ratio(ours.height, theirs.height),
  };
}

const band = (agreement) => (agreement >= 0.99 ? 'at_least_99' : agreement >= 0.95 ? 'at_least_95' : 'below_95');

// The MathJax render passes a logifos face is compared against: its own
// fonts (corpus/canon/mathjax, mathjax-newcm) beside every face, and the
// STIX Two font package (corpus/canon/mathjax-stix2) beside the
// stix-two-math face, which isolates the layout from the glyph design.
const mathjaxFontsFor = (font) => (font === 'stix-two-math' ? ['mathjax', 'mathjax-stix2'] : ['mathjax']);

async function rowFor(corpus, font, mathjaxFont, cases, logifosProfile = 'default') {
  const rows = [];
  let logifosRendered = 0;
  let mathjaxRendered = 0;
  let bothRendered = 0;
  let mathjaxErrors = 0;
  let multiline = 0;
  let overBudget = 0;
  let unparsable = 0;
  let textFallback = 0;
  const bands = { at_least_99: 0, at_least_95: 0, below_95: 0 };
  const inkDifferences = [];
  const sizeRatios = [];
  const widthRatios = [];
  const heightRatios = [];
  const stylesheet = mathjaxStylesheet(mathjaxFont);
  for (const item of cases) {
    const logifosDir = logifosProfile === 'mathjax' ? 'logifos-mathjax' : 'logifos';
    const logifosPath = join(canonRoot, logifosDir, font, `${item.key}.svg`);
    const mathjaxPath = join(canonRoot, mathjaxFont, `${item.key}.svg`);
    const mathjaxError = join(canonRoot, mathjaxFont, `${item.key}.error`);
    const hasLogifos = existsSync(logifosPath);
    const hasMathjax = existsSync(mathjaxPath);
    if (hasLogifos) logifosRendered += 1;
    if (hasMathjax) mathjaxRendered += 1;
    if (existsSync(mathjaxError)) mathjaxErrors += 1;
    if (!hasLogifos || !hasMathjax) continue;
    bothRendered += 1;
    const logifosArtifact = readFileSync(logifosPath, 'utf8');
    const mathjaxArtifact = readFileSync(mathjaxPath, 'utf8');
    const logifosSegments = svgSegments(logifosArtifact);
    const mathjaxSegments = svgSegments(mathjaxArtifact);
    if (logifosSegments.length !== 1) {
      throw new Error(`${corpus}/${item.id}: the logifos artifact carries ${logifosSegments.length} svg elements`);
    }
    if (mathjaxSegments.length !== 1) {
      // A multi-line MathJax document: counted as rendered, not compared.
      multiline += 1;
      continue;
    }
    if (TEXT_FALLBACK.test(mathjaxSegments[0])) {
      // MathJax's DOM-less placeholder box for a <text> element: counted as
      // rendered, not compared (rs#338).
      textFallback += 1;
      continue;
    }
    const compared = compare(logifosSegments[0], withStylesheet(mathjaxSegments[0], stylesheet));
    if (forceGc && process.memoryUsage().rss > RSS_GC_THRESHOLD) await collect();
    if (compared.too_large) {
      overBudget += 1;
      continue;
    }
    if (compared.unparsable) {
      unparsable += 1;
      continue;
    }
    const sizeRatio = Buffer.byteLength(logifosArtifact) / Buffer.byteLength(mathjaxArtifact);
    bands[band(compared.agreement)] += 1;
    inkDifferences.push(compared.ink_difference);
    sizeRatios.push(sizeRatio);
    widthRatios.push(compared.width_ratio);
    heightRatios.push(compared.height_ratio);
    rows.push({ corpus, font, mathjax_font: mathjaxFont, id: item.id, size_ratio: sizeRatio, ...compared });
  }
  const numeric = (values) => values.filter((value) => value !== null);
  return {
    summary: {
      corpus,
      font,
      logifos_profile: logifosProfile,
      mathjax_font: mathjaxFont,
      documents: cases.length,
      both_rendered: bothRendered,
      logifos_refused: cases.length - logifosRendered,
      mathjax_refused: cases.length - mathjaxRendered,
      mathjax_errors: mathjaxErrors,
      mathjax_multiline: multiline,
      raster_over_budget: overBudget,
      raster_unparsable: unparsable,
      raster_text_fallback: textFallback,
      agreement: bands,
      median_ink_difference: round(median(inkDifferences)),
      median_size_ratio: round(median(sizeRatios)),
      median_width_ratio: round(median(numeric(widthRatios))),
      median_height_ratio: round(median(numeric(heightRatios))),
    },
    rows,
  };
}

const TOP_CONSTRUCTS = 15;

// The below-99 % construct breakdown as Markdown: for each variant, the
// elements whose documents fall below 99 % and the leading constructs doing
// so, ranked by the below-99 % count (elements with none are omitted).
function breakdownMarkdown(receipt) {
  const breakdown = receipt.breakdown ?? {};
  const variants = Object.keys(breakdown).filter((variant) =>
    Object.values(breakdown[variant].by_element).some((entry) => entry.below_99 > 0),
  );
  if (variants.length === 0) return [];
  const label = (variant) => {
    const [mathjaxFont, profile] = variant.includes('/') ? variant.split('/') : [variant, 'default'];
    return `MathJax ${mathjaxFont === 'mathjax' ? 'own fonts' : 'STIX Two'}, logifos ${profile === 'mathjax' ? 'mathjax profile' : 'default'}`;
  };
  const table = (entries) => [
    '| construct | documents | below 99 % | below 95 % | share below 99 % |',
    '| --- | ---: | ---: | ---: | ---: |',
    ...entries
      .filter(([, entry]) => entry.below_99 > 0)
      .slice(0, TOP_CONSTRUCTS)
      .map(([name, entry]) => `| ${name} | ${entry.documents} | ${entry.below_99} | ${entry.below_95} | ${entry.share_below_99} |`),
  ];
  const lines = [
    '## Below 99 % by construct',
    '',
    'Counts from the corpus sources for every compared document: for each MathML element a document uses (a document can use several), how many of those documents fall below 99 % and below 95 % ink agreement; and the same tally by the document\'s leading construct (its outermost first element after <math> and <mrow>). Elements with no below-99 % document are omitted; each list is ranked by the below-99 % count and shows at most ' + TOP_CONSTRUCTS + '.',
  ];
  for (const variant of variants) {
    lines.push(
      '',
      `### ${label(variant)}`,
      '',
      'By element:',
      '',
      ...table(Object.entries(breakdown[variant].by_element)),
      '',
      'By leading construct:',
      '',
      ...table(Object.entries(breakdown[variant].by_leading)),
    );
  }
  return lines;
}

function markdown(receipt) {
  const { engines, rasterizer, px_per_em, dilation_px, corpora: rows, totals } = receipt;
  const label = (mathjaxFont) => (mathjaxFont === 'mathjax' ? 'own (NewCM)' : 'STIX Two (same face)');
  const profileLabel = (profile) => (profile === 'mathjax' ? 'mathjax' : 'default');
  const line = (row) =>
    `| ${row.corpus} | ${row.font} | ${profileLabel(row.logifos_profile)} | ${label(row.mathjax_font)} | ${row.documents} | ${row.both_rendered} | ${row.mathjax_multiline} | ${row.raster_over_budget} | ${row.raster_unparsable} | ${row.raster_text_fallback} | ${row.agreement.at_least_99} | ${row.agreement.at_least_95} | ${row.agreement.below_95} | ${row.median_ink_difference} | ${row.median_size_ratio} | ${row.median_width_ratio} | ${row.median_height_ratio} | ${row.logifos_refused}, ${row.mathjax_refused} |`;
  const totalLine = (variant, total) => {
    const [mathjaxFont, profile] = variant.includes('/') ? variant.split('/') : [variant, 'default'];
    const suffix = profile === 'mathjax' ? ', logifos mathjax profile' : '';
    return `| **total, MathJax ${mathjaxFont === 'mathjax' ? 'own fonts' : 'STIX Two'}${suffix}** | | | | ${total.documents} | ${total.both_rendered} | ${total.mathjax_multiline} | ${total.raster_over_budget} | ${total.raster_unparsable} | ${total.raster_text_fallback} | ${total.agreement.at_least_99} | ${total.agreement.at_least_95} | ${total.agreement.below_95} | ${total.median_ink_difference} | ${total.median_size_ratio} | ${total.median_width_ratio} | ${total.median_height_ratio} | ${total.logifos_refused}, ${total.mathjax_refused} |`;
  };
  return [
    `# Visual conformance receipt, ${receipt.date.slice(0, 10)}`,
    '',
    `Ink agreement of logifos's SVG against MathJax's for the same MathML, per corpus per grading font, rasterized at ${px_per_em} px/em with ${rasterizer.package} ${rasterizer.version}: each SVG from its viewBox, aligned at the viewBox origin, ink = alpha > ${receipt.ink_alpha}; a pixel of one mask without ink in the other's ${dilation_px} px dilation is a disagreement; agreement = 1 − disagreeing / union ink (a document where neither raster draws ink has no disagreeing pixel and agrees); the bands are documents at or above 99 % and 95 % agreement and below. A document MathJax lays out on several lines (one <svg> per line), whose raster would exceed ${receipt.max_raster_pixels.toLocaleString('en-US')} pixels, whose MathJax SVG embeds HTML the rasterizer cannot parse (an <annotation-xml> rendered in a foreignObject), or whose MathJax SVG carries a <text> element is counted as rendered and not compared: a character its bundled SVG font lacks (a mathtext variant, an unknown character, an explicit-font mtext) is written as <text> for the page's fonts to measure and draw, and the canon renderer's DOM-less liteDOM adaptor has no text metrics, so MathJax sizes it as a placeholder box (0.6 em wide, 0.95 em high per character). No system font is loaded. The size ratio is the SVG byte length (logifos / MathJax), the width and height ratios the rasters' pixel extents (logifos / MathJax). Refusals of either engine stay in the denominator: losses as prominent as wins.`,
    '',
    `logifos ${engines.logifos} (the corpus layout at ${receipt.logifos_layout_px} px/em, STIX Two Math and Cambria Math), MathJax ${engines.mathjax}. MathJax is rendered twice: with its own fonts (mathjax-newcm) beside every logifos face, and with the STIX Two Math font package (mathjax-stix2, the same design as logifos's stix-two-math grading face) beside the stix-two-math rows, which isolates the layout from the glyph design. The own-font rows compare different outlines and advances, so their agreement is a floor, not a layout verdict. Where the mathjax-profile canon exists (corpus/canon/logifos-mathjax/<font>/, rendered with profile: "mathjax" and MathJax's display convention), its rows sit beside the default ones.`,
    '',
    '| corpus | logifos font | logifos profile | MathJax font | documents | both rendered | multi-line, not compared | over budget, not compared | unparsable, not compared | text fallback, not compared | ≥ 99 % | ≥ 95 % | < 95 % | median ink difference | median size ratio | median width ratio | median height ratio | refused: logifos, MathJax |',
    '| --- | --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |',
    ...rows.map(line),
    ...Object.entries(totals).map(([variant, total]) => totalLine(variant, total)),
    ...breakdownMarkdown(receipt),
    '',
    `Rasterizer: ${rasterizer.package} ${rasterizer.version}; platform ${receipt.platform.os} ${receipt.platform.arch}; node ${receipt.platform.node}.`,
  ].join('\n');
}

const started = new Date();
const summaries = [];
const rowsByVariant = {};
const constructsByCase = new Map();
// The default canon under corpus/canon/logifos/<font>/ is always read; the
// mathjax-profile canon (corpus/canon/logifos-mathjax/<font>/, rendered with
// profile: "mathjax" and MathJax's display convention, rs#284) joins the
// receipt where it has been rendered.
const profilesFor = (font) => {
  const profiles = ['default'];
  if (existsSync(join(canonRoot, 'logifos-mathjax', font))) profiles.push('mathjax');
  return profiles;
};
const variantKey = (mathjaxFont, profile) => (profile === 'default' ? mathjaxFont : `${mathjaxFont}/${profile}`);
for (const corpus of corpora()) {
  const cases = mathmlCases(corpus);
  if (cases.length === 0) continue;
  for (const item of cases) constructsByCase.set(`${corpus}\0${item.id}`, item.constructs);
  for (const font of gradingFonts()) {
    for (const logifosProfile of profilesFor(font)) {
      for (const mathjaxFont of mathjaxFontsFor(font)) {
        const { summary, rows } = await rowFor(corpus, font, mathjaxFont, cases, logifosProfile);
        summaries.push(summary);
        const key = variantKey(mathjaxFont, logifosProfile);
        (rowsByVariant[key] ??= []).push(...rows);
        console.error(
          `${corpus} ${font} [${logifosProfile}] vs ${mathjaxFont}: ${summary.both_rendered}/${summary.documents} both rendered, median ink difference ${summary.median_ink_difference}`,
        );
      }
    }
  }
}
if (summaries.length === 0) throw new Error('no MathML cases found: fetch the corpora and run the canon renderers first');

const numeric = (values) => values.filter((value) => value !== null);
const totalFor = (variant) => {
  const variantSummaries = summaries.filter(
    (row) => variantKey(row.mathjax_font, row.logifos_profile) === variant,
  );
  const variantRows = rowsByVariant[variant];
  return {
    documents: variantSummaries.reduce((n, row) => n + row.documents, 0),
    both_rendered: variantSummaries.reduce((n, row) => n + row.both_rendered, 0),
    mathjax_multiline: variantSummaries.reduce((n, row) => n + row.mathjax_multiline, 0),
    raster_over_budget: variantSummaries.reduce((n, row) => n + row.raster_over_budget, 0),
    raster_unparsable: variantSummaries.reduce((n, row) => n + row.raster_unparsable, 0),
    raster_text_fallback: variantSummaries.reduce((n, row) => n + row.raster_text_fallback, 0),
    logifos_refused: variantSummaries.reduce((n, row) => n + row.logifos_refused, 0),
    mathjax_refused: variantSummaries.reduce((n, row) => n + row.mathjax_refused, 0),
    agreement: {
      at_least_99: variantSummaries.reduce((n, row) => n + row.agreement.at_least_99, 0),
      at_least_95: variantSummaries.reduce((n, row) => n + row.agreement.at_least_95, 0),
      below_95: variantSummaries.reduce((n, row) => n + row.agreement.below_95, 0),
    },
    median_ink_difference: round(median(variantRows.map((row) => row.ink_difference))),
    median_size_ratio: round(median(variantRows.map((row) => row.size_ratio))),
    median_width_ratio: round(median(numeric(variantRows.map((row) => row.width_ratio)))),
    median_height_ratio: round(median(numeric(variantRows.map((row) => row.height_ratio)))),
  };
};
const totals = Object.fromEntries(
  Object.keys(rowsByVariant)
    .filter((variant) => rowsByVariant[variant].length > 0)
    .map((variant) => [variant, totalFor(variant)]),
);
// Below-99 % documents attributed to the constructs their corpus sources use:
// `by_element` counts each compared document once per MathML element it uses
// (a document can use several), `by_leading` once under its outermost first
// construct. Each entry carries the documents, the below-99 % and below-95 %
// counts and the below-99 % share.
function breakdownFor(variantRows) {
  const byElement = new Map();
  const byLeading = new Map();
  const bump = (map, key, agreement) => {
    const entry = map.get(key) ?? { documents: 0, below_99: 0, below_95: 0 };
    entry.documents += 1;
    if (agreement < 0.99) entry.below_99 += 1;
    if (agreement < 0.95) entry.below_95 += 1;
    map.set(key, entry);
  };
  for (const row of variantRows) {
    const constructs = constructsByCase.get(`${row.corpus}\0${row.id}`);
    if (!constructs) continue;
    for (const element of constructs.elements) bump(byElement, element, row.agreement);
    bump(byLeading, constructs.leading ?? '(none)', row.agreement);
  }
  const ranked = (map) =>
    Object.fromEntries(
      [...map.entries()]
        .map(([key, value]) => [key, { ...value, share_below_99: round(value.below_99 / value.documents) }])
        .sort(
          (a, b) =>
            b[1].below_99 - a[1].below_99 ||
            b[1].documents - a[1].documents ||
            a[0].localeCompare(b[0]),
        ),
    );
  return { by_element: ranked(byElement), by_leading: ranked(byLeading) };
}
const breakdown = Object.fromEntries(
  Object.keys(rowsByVariant)
    .filter((variant) => rowsByVariant[variant].length > 0)
    .map((variant) => [variant, breakdownFor(rowsByVariant[variant])]),
);
const receipt = {
  format_version: 1,
  date: started.toISOString(),
  platform: { os: process.platform, arch: process.arch, node: process.version },
  engines: { logifos: workspaceVersion(), mathjax: mathjaxVersion() },
  rasterizer: { package: '@resvg/resvg-js', version: resvgVersion() },
  px_per_em: PX_PER_EM,
  logifos_layout_px: LOGIFOS_LAYOUT_PX,
  dilation_px: DILATION_PX,
  ink_alpha: INK_ALPHA,
  max_raster_pixels: MAX_RASTER_PIXELS,
  totals,
  breakdown,
  corpora: summaries,
};
const outBase = join(here, out);
mkdirSync(dirname(outBase), { recursive: true });
writeFileSync(`${outBase}.json`, `${JSON.stringify(receipt, null, 2)}\n`);
writeFileSync(`${outBase}.md`, `${markdown(receipt)}\n`);
console.log(markdown(receipt));
console.error(`wrote ${outBase}.json and ${outBase}.md`);
