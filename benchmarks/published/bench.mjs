#!/usr/bin/env node
// Head-to-head render timing over the fetched reference corpora: logifos
// against MathJax on the MathML corpora, and logifos against KaTeX on the
// LaTeX corpus (logifos converts through plurimath's facade and renders
// through its native stages).
//
//   node benchmarks/published/bench.mjs [--runs 15] [--only corpus] [--out results/<name>] [--skip-katex]
//
// Every engine renders byte-identical documents (hashes checked against the
// corpus manifests) through its canonical native binding; a render is timed
// only after one full render proved the engine consumes the document; each
// timing is the minimum of N runs per document. The receipt (JSON and
// Markdown) names every engine version and records refusals with the same
// prominence as timings.
import { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { performance } from 'node:perf_hooks';
import YAML from 'yaml';
import katex from 'katex';
import { markdown } from './receipt.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, '..', '..');
const corporaRoot = join(root, 'corpus/reference');
const args = Object.fromEntries(
  process.argv.slice(2).flatMap((arg, index, all) =>
    arg.startsWith('--') ? [[arg.slice(2), all[index + 1]?.startsWith('--') ? true : all[index + 1]]] : [],
  ),
);
const runs = Number(args.runs ?? 15);
const boundaryRuns = Number(args['boundary-runs'] ?? 3);
const out = args.out ?? `results/${new Date().toISOString().slice(0, 10)}-render`;
const sha256 = (bytes) => createHash('sha256').update(bytes).digest('hex');

function corpora() {
  const listed = JSON.parse(readFileSync(join(corporaRoot, 'sources.json'), 'utf8')).sources.map((s) => s.id);
  return listed
    .filter((id) => (!args.only || id === args.only) && existsSync(join(corporaRoot, id, 'manifest.json')))
    .sort();
}

// The same selection the canon renderers make: a manifest's MathML cases,
// the XML prolog stripped because MathJax's liteDOM reads it as a second root.
function mathmlCases(corpus) {
  const manifest = JSON.parse(readFileSync(join(corporaRoot, corpus, 'manifest.json'), 'utf8'));
  return (manifest.cases ?? [])
    .filter((item) => item.input_kind === 'mathml')
    .map((item) => {
      const bytes = readFileSync(join(corporaRoot, corpus, item.path));
      if (sha256(bytes) !== item.sha256) throw new Error(`${corpus}/${item.id}: corpus hash mismatch`);
      return {
        id: `${corpus}/${item.id}`,
        corpus,
        source: bytes.toString('utf8').replace(/^\s*<\?xml[^?]*\?>/, '').trim(),
      };
    });
}

// KaTeX's own corpus: the screenshotter's LaTeX strings.
function latexCases() {
  const text = readFileSync(join(corporaRoot, 'katex/screenshotter/ss_data.yaml'), 'utf8');
  const mapping = YAML.parse(text);
  return Object.entries(mapping)
    .filter(([, value]) => typeof value === 'string' || typeof value?.tex === 'string')
    .map(([name, value]) => ({
      id: `katex/ss_data/${name}`,
      corpus: 'katex',
      source: typeof value === 'string' ? value : value.tex,
    }))
    .sort((a, b) => a.id.localeCompare(b.id));
}

// The least of N timings of `run`, in nanoseconds, after `run` succeeded once.
function minOf(run) {
  const size = run();
  let best = Infinity;
  for (let _ = 0; _ < runs; _ += 1) {
    const start = performance.now();
    run();
    best = Math.min(best, (performance.now() - start) * 1e6);
  }
  return { ns: best, size };
}

function stats(values) {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  const at = (q) => sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))];
  const sum = sorted.reduce((a, b) => a + b, 0);
  return {
    n: sorted.length,
    mean_ns: sum / sorted.length,
    p50_ns: at(0.5),
    p90_ns: at(0.9),
    min_ns: sorted[0],
    max_ns: sorted[sorted.length - 1],
  };
}

// logifos through its facade: the native example times each case the
// boundary renders and names the refusal of the rest.
function logifosLeg(cases) {
  const font = JSON.parse(readFileSync(join(root, 'corpus/fonts.json'), 'utf8')).fonts[0];
  const fontPath = join(root, 'corpus/fonts', font.id, font.path.split('/').at(-1));
  const casesFile = join(tmpdir(), `logifos-published-cases-${process.pid}.json`);
  writeFileSync(
    casesFile,
    JSON.stringify({ font: { path: fontPath, id: font.id }, runs, boundary_runs: boundaryRuns, cases }),
  );
  const build = spawnSync(
    'cargo',
    ['build', '--release', '--quiet', '-p', 'logifos', '--example', 'throughput'],
    { cwd: root, stdio: 'inherit' },
  );
  if (build.status !== 0) throw new Error('the throughput example did not build');
  const binary = join(root, 'target/release/examples', process.platform === 'win32' ? 'throughput.exe' : 'throughput');
  const run = spawnSync(binary, [casesFile], { cwd: root, maxBuffer: 1 << 30, encoding: 'utf8' });
  if (run.status !== 0) throw new Error(`the throughput example failed: ${run.stderr}`);
  const lines = run.stdout.trim().split('\n').map((line) => JSON.parse(line));
  return { version: lines[0].engine, records: new Map(lines.slice(1).map((record) => [record.id, record])) };
}

// The LaTeX corpus has no facade boundary leg (the facade's parse op takes
// MathML): logifos's LaTeX column is the plurimath conversion followed by
// the native stages with the font loaded once, timed by the same example.
function logifosLatexLeg(cases) {
  const leg = logifosLeg(cases.map((item) => ({ ...item, format: 'latex' })));
  const records = new Map();
  for (const [id, record] of leg.records) {
    records.set(id, typeof record.hot_ns === 'number'
      ? { ns: record.hot_ns, size: record.output_bytes }
      : { refused: record.native_refused ?? record.refused });
  }
  return { version: leg.version, records };
}

async function mathjaxLeg(cases) {
  const env = join(root, 'corpus/canon/mathjax-env');
  const require = createRequire(join(env, 'node_modules/mathjax/package.json'));
  const pin = JSON.parse(readFileSync(join(root, 'corpus/canon/mathjax.json'), 'utf8'));
  const mathjax = require('mathjax');
  const startup = await new Promise((resolve, reject) =>
    mathjax
      .init({
        loader: { load: ['adaptors/liteDOM', 'input/mml', 'input/mml/entities', 'output/svg'] },
        startup: { typeset: false },
      })
      .then(() => resolve(mathjax.startup))
      .catch(reject),
  );
  const convert = (source) => startup.adaptor.outerHTML(startup.document.convert(source));
  const records = new Map();
  for (const { id, source } of cases) {
    try {
      const { ns, size } = minOf(() => convert(source).length);
      records.set(id, { ns, size });
    } catch (error) {
      records.set(id, { refused: String(error.message ?? error).split('\n')[0].slice(0, 160) });
    }
  }
  return { version: pin.version, records };
}

// KaTeX typesets LaTeX; logifos converts it through plurimath-facade and
// renders it through the native stages.
function katexLeg(cases) {
  const version = JSON.parse(readFileSync(join(here, 'node_modules/katex/package.json'), 'utf8')).version;
  const render = (source) => katex.renderToString(source, { throwOnError: true, displayMode: false, output: 'html' });
  const records = new Map();
  for (const { id, source } of cases) {
    try {
      const { ns, size } = minOf(() => render(source).length);
      records.set(id, { ns, size });
    } catch (error) {
      records.set(id, { refused: String(error.message ?? error).split('\n')[0].slice(0, 160) });
    }
  }
  return { version, records };
}

function summarize(cases, legs) {
  const byCorpus = [];
  for (const corpus of [...new Set(cases.map((c) => c.corpus))]) {
    const subset = cases.filter((c) => c.corpus === corpus);
    const row = { corpus, cases: subset.length, source_bytes: subset.reduce((a, c) => a + c.source.length, 0) };
    for (const [name, leg] of Object.entries(legs)) {
      const timed = subset.filter((c) => leg.records.get(c.id)?.ns !== undefined);
      row[name] = {
        ...stats(timed.map((c) => leg.records.get(c.id).ns)),
        refused: subset.length - timed.length,
        output_bytes: timed.reduce((a, c) => a + leg.records.get(c.id).size, 0),
      };
    }
    const shared = subset.filter((c) => Object.values(legs).every((leg) => leg.records.get(c.id)?.ns !== undefined));
    row.shared = {
      n: shared.length,
      ...Object.fromEntries(
        Object.entries(legs).map(([name, leg]) => [name, stats(shared.map((c) => leg.records.get(c.id).ns))]),
      ),
    };
    byCorpus.push(row);
  }
  return byCorpus;
}

const started = new Date();
const cases = corpora().flatMap(mathmlCases);
console.log(`mathml cases: ${cases.length} across ${corpora().join(', ')}; runs per timing: ${runs}`);
const logifos = logifosLeg(cases);
console.log(`logifos ${logifos.version}: ${[...logifos.records.values()].filter((r) => r.parse_ns !== undefined).length} rendered through the boundary`);
const mathjax = await mathjaxLeg(cases);
console.log(`MathJax ${mathjax.version}: ${[...mathjax.records.values()].filter((r) => r.ns !== undefined).length} rendered`);
// logifos has two numbers. The boundary is a parse request plus a render
// request - MathML in, the SVG document out, as MathJax's convert takes the
// MathML and returns the SVG - and it pays the font's decode, hash and
// parse on every request. The native stages run with the font loaded once
// beforehand, the way a host that keeps its fonts loaded pays it. A case the
// native stages refuse while the boundary rendered it is counted, not hidden.
function logifosLegs(records) {
  const boundary = new Map();
  const native = new Map();
  let nativeRefused = 0;
  for (const [id, record] of records) {
    if (record.parse_ns === undefined) {
      boundary.set(id, record);
      continue;
    }
    boundary.set(id, { ns: record.parse_ns + record.render_ns, size: record.response_bytes });
    if (record.hot_ns === null) {
      nativeRefused += 1;
      native.set(id, { refused: record.native_refused });
    } else {
      native.set(id, { ns: record.hot_ns, size: record.response_bytes });
    }
  }
  return { boundary, native, nativeRefused };
}

const legs = logifosLegs(logifos.records);
const tables = summarize(cases, {
  logifos: { records: legs.boundary },
  native: { records: legs.native },
  mathjax,
});

let katexTable = null;
let katexVersion;
if (!args['skip-katex'] && (!args.only || args.only === 'katex')) {
  if (existsSync(join(corporaRoot, 'katex/screenshotter/ss_data.yaml'))) {
    const latex = latexCases();
    const katexRun = katexLeg(latex);
    katexVersion = katexRun.version;
    const logifosLatex = logifosLatexLeg(latex);
    const typeset = [...katexRun.records.values()].filter((r) => r.ns !== undefined).length;
    const rendered = [...logifosLatex.records.values()].filter((r) => r.ns !== undefined).length;
    console.log(`KaTeX ${katexVersion}: ${typeset} of ${latex.length} LaTeX cases typeset; logifos converts and renders ${rendered} of ${latex.length}`);
    const row = summarize(latex, { katex: katexRun, logifos: logifosLatex })[0];
    katexTable = { cases: latex.length, katex: row.katex, logifos: row.logifos, shared: row.shared };
  } else {
    console.log('KaTeX corpus not fetched; its leg is skipped');
  }
}

const receipt = {
  format_version: 1,
  date: started.toISOString(),
  runs: { native_and_mathjax: runs, boundary: boundaryRuns },
  platform: { os: process.platform, arch: process.arch, node: process.version },
  engines: { logifos: logifos.version, mathjax: mathjax.version, katex: katexVersion },
  note: 'logifos is measured twice: through its facade boundary (parse + render requests, the font decoded, hashed and parsed per request) and through its native stages with the font loaded once. A case the native stages refuse after the boundary rendered it is counted in native_refused. On the LaTeX corpus the logifos column is the plurimath conversion followed by the native stages with the font loaded once.',
  native_refused: legs.nativeRefused,
  corpora: tables,
  katex: katexTable,
};

const outBase = join(here, out);
mkdirSync(dirname(outBase), { recursive: true });
writeFileSync(`${outBase}.json`, `${JSON.stringify(receipt, null, 2)}\n`);
writeFileSync(`${outBase}.md`, markdown(receipt));
console.log(markdown(receipt));
console.log(`\nwrote ${outBase}.json and ${outBase}.md`);
