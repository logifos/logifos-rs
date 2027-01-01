// The receipt's Markdown, from its JSON: one table over the shared set.
//
//   node benchmarks/published/receipt.mjs results/<name>.json
//
// bench.mjs writes both from the same numbers; this renders a kept JSON
// again (a table over a different slice is a different receipt, never an
// edit of this one).
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const µs = (ns) => (ns / 1000).toFixed(2);
const cell = (stats) => (stats?.n ? `${µs(stats.mean_ns)} / ${µs(stats.p50_ns)}` : '-');
const ratio = (shared, name) =>
  shared[name] && shared.mathjax ? (shared[name].mean_ns / shared.mathjax.mean_ns).toFixed(2) : '-';

export function markdown(receipt) {
  const { runs, corpora, engines, katex, native_refused, platform } = receipt;
  return [
    `# Render timing receipt, ${receipt.date.slice(0, 10)}`,
    '',
    `Min-of-${runs.native_and_mathjax} per document for the native and MathJax timings, min-of-${runs.boundary} for the facade timings (each facade request pays the font), after one full render proved consumption. Mean / median µs per document on the shared set, ${platform.os} ${platform.arch}.`,
    '',
    `logifos ${engines.logifos}, MathJax ${engines.mathjax} (MathML to SVG in Node)${katex ? `, KaTeX ${engines.katex} (LaTeX to HTML in Node)` : ''}.`,
    '',
    'logifos is measured twice: **facade** is a parse request plus a render request over the facade, which',
    'decodes, hashes and parses the font on every request; **native** is the same render through the native',
    'stages with the font loaded once beforehand. MathJax loads its fonts at startup. The engine columns are',
    'the shared means and medians; the ratios are the shared means against MathJax.',
    '',
    '| corpus | cases | shared | logifos facade | logifos native | MathJax | native / MathJax | facade / MathJax | refused: logifos, MathJax |',
    '| --- | --- | --- | --- | --- | --- | --- | --- | --- |',
    ...corpora.map((row) => {
      const shared = row.shared;
      return `| ${row.corpus} | ${row.cases} | ${shared.n} | ${cell(shared.logifos)} | ${cell(shared.native)} | ${cell(shared.mathjax)} | ${ratio(shared, 'native')} | ${ratio(shared, 'logifos')} | ${row.logifos.refused}, ${row.mathjax.refused} |`;
    }),
    '',
    `Cases the native stages refused after the facade rendered them: ${native_refused}.`,
    '',
    ...(katex
      ? [
          katex.logifos
            ? `KaTeX ${engines.katex} on its own LaTeX corpus: ${katex.katex?.n ?? 0} of ${katex.cases} typeset, mean ${µs(katex.katex?.mean_ns ?? 0)} µs, median ${µs(katex.katex?.p50_ns ?? 0)} µs per document. logifos converts LaTeX through plurimath's facade and renders it through the native stages with the font loaded once: ${katex.logifos.n ?? 0} of ${katex.cases} rendered, mean ${µs(katex.logifos.mean_ns ?? 0)} µs, median ${µs(katex.logifos.p50_ns ?? 0)} µs per document. Shared set: ${katex.shared?.n ?? 0} documents.`
            : `KaTeX ${engines.katex} on its own LaTeX corpus: ${katex.katex?.n ?? 0} of ${katex.cases} typeset, mean ${µs(katex.katex?.mean_ns ?? 0)} µs, median ${µs(katex.katex?.p50_ns ?? 0)} µs per document. logifos reads LaTeX through the plurimath conversion once #94 lands, so it has no column here yet.`,
          '',
        ]
      : []),
  ].join('\n');
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const source = process.argv[2];
  if (!source) {
    console.error('usage: node benchmarks/published/receipt.mjs results/<name>.json');
    process.exit(2);
  }
  const receipt = JSON.parse(readFileSync(source, 'utf8'));
  const out = source.replace(/\.json$/, '.md');
  writeFileSync(out, `${markdown(receipt)}\n`);
  console.log(`wrote ${out}`);
}
