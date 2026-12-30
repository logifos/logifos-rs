import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createRequire } from 'node:module';
import { readFileSync, cpSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { resolve, join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';
import test from 'node:test';

const root = resolve(process.env.WASM_ARTIFACT_DIR);
const require = createRequire(import.meta.url);
const node = require(join(root, 'nodejs/index.js'));
const web = await import(pathToFileURL(join(root, 'web/index.js')));
// The initializer returns the instance's exports; the Node glue keeps its own instance private.
const webMemory = (await web.default({ module_or_path: readFileSync(join(root, 'web/logifos_bg.wasm')) })).memory;
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });
const negotiate = { abi_version: 1, schema_version: 1, op: 'negotiate' };
const parse = { ...negotiate, op: 'parse', format: 'mathml', source: '<math/>' };
const identity = { origin: 'https://example.invalid/formula', revision: 'a'.repeat(40), schema_path: 'formula.json', sha256: '0'.repeat(64) };
const render = { ...negotiate, op: 'render', formula: {}, formula_contract: identity, output: 'svg' };
const transform = { ...negotiate, op: 'transform', format: 'mathml', direction: 'syntax_to_formula', input: {}, input_contract: identity, output_contract: identity };
// The result shapes as the facade implements them (MIGRATION.md, "The wire
// contract as implemented"): capabilities carry a kind; parse and render do not.
const RESULTS = ['abi_versions,formula_contract,implemented_operations,kind,limits,outputs,schema_versions,syntax_contract',
    'formula_contract,model', 'receipt,svg', 'items'];
const wire = value => value instanceof Uint8Array ? value : encoder.encode(typeof value === 'string' ? value : JSON.stringify(value));
function reply(value, runtime = node) {
    const input = wire(value);
    const before = input.slice();
    const output = runtime.request_json(input);
    assert.deepEqual(input, before, 'caller input must stay unchanged');
    assert(output instanceof Uint8Array);
    const result = JSON.parse(decoder.decode(output));
    assert.equal(result.abi_version, 1);
    assert.equal(result.schema_version, 1);
    if (result.ok) assert(RESULTS.includes(Object.keys(result.result).sort().join()), 'an implemented result shape: ' + Object.keys(result.result));
    else {
        assert.deepEqual(Object.keys(result.error).sort(), ['code', 'message', 'path', 'stage']);
        assert.equal(typeof result.error.path, 'string');
        assert(result.error.message.length > 0 && result.error.message.length <= 1024);
        assert(!('result' in result));
    }
    return result;
}
function refuses(input, code, runtime = node) {
    const result = reply(input, runtime);
    assert.equal(result.ok, false);
    assert.equal(result.error.code, code);
    return result;
}
const font = data => ({ id: 'test', sha256: createHash('sha256').update(data).digest('hex'), bytes_base64: data.toString('base64'), face_index: 0 });
const withFont = (data, limits = {}) => ({ ...negotiate, options: { fonts: [font(data)], fallback_order: ['test'], limits } });
const limits = reply(negotiate).result.limits;

// Every name describes an executed behavior, not a rendering assertion.
test('negotiate: exact wire versions, the implemented operations, isolated per-call options', () => {
    const capabilities = reply(negotiate).result;
    assert.equal(capabilities.kind, 'capabilities');
    assert.deepEqual([capabilities.abi_versions, capabilities.schema_versions], [[1], [1]]);
    assert.deepEqual(capabilities.implemented_operations, ['negotiate', 'parse', 'render', 'batch']);
    assert.deepEqual(capabilities.outputs, ['svg']);
    // The Formula contract the engine pins; the MathML syntax pin stays null.
    assert.match(capabilities.formula_contract.revision, /^[0-9a-f]{40}$/);
    assert.match(capabilities.formula_contract.sha256, /^[0-9a-f]{64}$/);
    assert.equal(capabilities.syntax_contract, null);
    refuses({ ...negotiate, abi_version: 2 }, 'UNSUPPORTED_ABI');
    refuses({ ...negotiate, schema_version: 2 }, 'UNSUPPORTED_SCHEMA');
    refuses({ ...negotiate, abi_version: 1.0, schema_version: '1' }, 'UNSUPPORTED_SCHEMA');
    refuses({ ...negotiate, options: { mystery: true } }, 'UNKNOWN_OPTION');
    refuses({ ...negotiate, unknown: true }, 'INVALID_REQUEST');
    refuses({ op: 'render' }, 'INVALID_REQUEST');
    refuses({ ...negotiate, op: 'unknown' }, 'INVALID_REQUEST');
    assert.equal(reply(negotiate).ok, true);
});

test('malformed-request: invalid UTF-8, BOM, duplicate keys, surrogates, numbers and trailing bytes', () => {
    for (const input of [Uint8Array.of(0xff), '"\\ud800"', '"\\udc00"']) refuses(input, 'INVALID_UTF8');
    for (const input of ['', '{', 'null', '[]', 'true', 'NaN', '1e999', '{}{}', '\ufeff{}',
        '{"op":"negotiate","op":"parse"}', '{"a":{"x":1,"\\u0078":2}}', '{"x":Infinity}']) {
        refuses(input, ['null', '[]', 'true'].includes(input) ? 'INVALID_REQUEST' : 'INVALID_JSON');
    }
});

test('refusal: parse refuses typed, render needs a font and the pinned contract, transform is unpinned', () => {
    const parsed = reply(parse);
    assert.equal(parsed.ok, true);
    assert.equal(parsed.result.model.class, 'Math::Formula');
    assert.deepEqual(parsed.result.formula_contract, reply(negotiate).result.formula_contract);
    // A refused parse points at the source, in the order the facade refuses.
    refuses({ ...parse, source: '<math>' }, 'INVALID_SOURCE');
    refuses({ ...parse, source: 'x' }, 'INVALID_SOURCE');
    // The conversion is plurimath's: an unknown element reads as absent
    // (plurimath 0.1.9), while malformed source still refuses the parse.
    assert.equal(reply({ ...parse, source: '<math><nope/></math>' }).ok, true);
    // A presentation hint with no wire slot refuses at parse and names it.
    // mathbackground rides the hint carrier (rs#161): the parse succeeds.
    assert.equal(
        reply({ ...parse, source: '<math><mstyle mathbackground="red"><mi>x</mi></mstyle></math>' }).ok,
        true,
    );
    refuses(render, 'MISSING_FONT');
    refuses({ ...render, formula_contract: {} }, 'INVALID_REQUEST');
    refuses({ ...render, formula_contract: { ...identity, sha256: '0' } }, 'INVALID_REQUEST');
    refuses({ ...render, options: withFont(Buffer.from('fresh identity-only bytes')).options }, 'UNSUPPORTED_CONTRACT');
    refuses({ ...render, output: 'png' }, 'UNSUPPORTED_OUTPUT');
    refuses({ ...parse, source: 1 }, 'INVALID_REQUEST');
    // LaTeX converts through plurimath's facade beside MathML: a valid
    // source parses to the Formula model, a refused conversion and an
    // unknown notation stay typed.
    const latex = reply({ ...parse, format: 'latex', source: 'x + 1' });
    assert.equal(latex.ok, true);
    assert.equal(latex.result.model.class, 'Math::Formula');
    refuses({ ...parse, format: 'latex', source: '\\frac{a}{' }, 'INVALID_SOURCE');
    refuses({ ...parse, format: 'asciimath' }, 'INVALID_REQUEST');
    // A batch carries many items under one options block: each item answers
    // with its own result or typed refusal and the batch continues.
    const batch = reply({ ...negotiate, op: 'batch', items: [
        { op: 'parse', format: 'mathml', source: '<math/>' },
        { op: 'parse', format: 'latex', source: '\\frac{a}{' },
        { op: 'parse', format: 'asciimath', source: 'x' },
    ] });
    assert.equal(batch.ok, true);
    assert.equal(batch.result.items.length, 3);
    assert.equal(batch.result.items[0].ok, true);
    assert.equal(batch.result.items[1].error.code, 'INVALID_SOURCE');
    assert.equal(batch.result.items[1].error.path, '/source');
    assert.equal(batch.result.items[2].error.code, 'INVALID_REQUEST');
    refuses({ ...negotiate, op: 'batch', items: 'x' }, 'INVALID_REQUEST');
    refuses(transform, 'UNPINNED_CONTRACT');
});

test('render: a parsed model renders to an SVG through a real face', { skip: !process.env.WASM_TEST_FONT && 'set WASM_TEST_FONT to a math font file' }, () => {
    const bytes = readFileSync(process.env.WASM_TEST_FONT);
    const source = '<math><mi>x</mi><mo>+</mo><msup><mi>y</mi><mn>2</mn></msup></math>';
    const parsed = reply({ ...parse, source }).result;
    const rendered = reply({ ...negotiate, op: 'render', formula: parsed.model, formula_contract: parsed.formula_contract,
        output: 'svg', options: { fonts: [font(bytes)], fallback_order: ['test'] } });
    assert.equal(rendered.ok, true, JSON.stringify(rendered.error));
    assert.match(rendered.result.svg, /^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg"/);
    assert(rendered.result.svg.includes('<path'));
    const receipt = rendered.result.receipt;
    assert.equal(receipt.svg_sha256, createHash('sha256').update(rendered.result.svg, 'utf8').digest('hex'), 'the receipt hashes the SVG bytes');
    assert(receipt.engine_version.length > 0, 'the receipt names the engine version');
    assert.deepEqual(receipt.fonts, [{ id: 'test', sha256: font(bytes).sha256, face_index: 0 }], 'the receipt names the face with the proven hash');
    assert.deepEqual(receipt.formula_contract, parsed.formula_contract, 'the receipt carries the contract identity');
});

test('limit: exact request-byte boundary and refusal before copying huge caller input', () => {
    const input = wire(parse);
    const exact = new Uint8Array(limits.request_bytes).fill(32);
    exact.set(input);
    assert.equal(reply(exact).ok, true, 'a request of exactly the limit is read');
    refuses(new Uint8Array(limits.request_bytes + 1), 'RESOURCE_LIMIT');
    refuses(new Uint8Array(limits.request_bytes * 8), 'RESOURCE_LIMIT');
    refuses({ ...negotiate, options: { limits: { request_bytes: 1 } } }, 'RESOURCE_LIMIT');
    refuses({ ...negotiate, options: { limits: { request_bytes: limits.request_bytes + 1 } } }, 'INVALID_REQUEST');
});

test('limit: UTF-8 source bytes, container depth, lower and raised caller budgets', () => {
    // At the limit the source is read and refused as MathML; past it, as a limit.
    refuses({ ...parse, source: 'é'.repeat(limits.source_bytes / 2) }, 'INVALID_SOURCE');
    refuses({ ...parse, source: 'é'.repeat(limits.source_bytes / 2 + 1) }, 'RESOURCE_LIMIT');
    refuses('['.repeat(limits.json_depth) + ']'.repeat(limits.json_depth), 'INVALID_REQUEST');
    refuses('['.repeat(limits.json_depth + 1) + ']'.repeat(limits.json_depth + 1), 'RESOURCE_LIMIT');
    refuses({ ...negotiate, options: { limits: { json_depth: 1 } } }, 'RESOURCE_LIMIT');
    for (const value of [0, -1, 1.5, limits.json_depth + 1, '8', null]) {
        refuses({ ...negotiate, options: { limits: { json_depth: value } } }, 'INVALID_REQUEST');
    }
    refuses({ ...negotiate, options: { limits: { unknown: 1 } } }, 'INVALID_REQUEST');
    refuses({ ...negotiate, options: { limits: { response_bytes: 1 } } }, 'RESOURCE_LIMIT');
    refuses({ ...parse, options: { limits: { response_bytes: 1 } } }, 'RESOURCE_LIMIT');
    refuses({ ...parse, options: { limits: { source_bytes: 1 } } }, 'RESOURCE_LIMIT');
});

test('limit: font identity, base64, count and decoded budgets without font qualification', () => {
    const bytes = Buffer.alloc(limits.font_bytes, 65);
    assert.equal(reply(withFont(bytes)).ok, true);
    refuses(withFont(Buffer.alloc(limits.font_bytes + 1, 65)), 'RESOURCE_LIMIT');
    refuses(withFont(bytes, { total_font_bytes: limits.total_font_bytes - 1 }), 'RESOURCE_LIMIT');
    refuses(withFont(Buffer.from('xy'), { font_bytes: 1 }), 'RESOURCE_LIMIT');
    const first = font(Buffer.alloc(70_000, 65));
    const second = { ...font(Buffer.alloc(70_000, 66)), id: 'other' };
    // The total is the caller's to lower; the ceiling equals one font's.
    assert.equal(reply({ ...negotiate, options: { fonts: [first, second], fallback_order: ['test', 'other'] } }).ok, true);
    refuses({ ...negotiate, options: { fonts: [first, second], fallback_order: ['test', 'other'], limits: { total_font_bytes: 100_000 } } }, 'RESOURCE_LIMIT');
});

test('malformed-request: font checks and scalar options remain per-call', () => {
    const valid = withFont(Buffer.from('identity bytes'));
    const cases = [
        [{ ...valid.options.fonts[0], sha256: '0'.repeat(64) }, 'FONT_HASH_MISMATCH'],
        [{ ...valid.options.fonts[0], bytes_base64: 'YQ' }, 'INVALID_FONT'],
        [{ ...valid.options.fonts[0], bytes_base64: 'YR==' }, 'INVALID_FONT'],
        [{ ...font(Buffer.alloc(0)) }, 'INVALID_FONT'],
        [{ ...valid.options.fonts[0], face_index: 65536 }, 'INVALID_REQUEST'],
    ];
    for (const [resource, code] of cases) refuses({ ...valid, options: { fonts: [resource], fallback_order: ['test'] } }, code);
    refuses({ ...valid, options: { ...valid.options, fonts: Array(17).fill(valid.options.fonts[0]) } }, 'INVALID_REQUEST');
    refuses({ ...valid, options: { ...valid.options, fallback_order: [] } }, 'INVALID_FONT');
    refuses({ ...valid, options: { ...valid.options, fallback_order: ['test', 'test'] } }, 'INVALID_FONT');
    refuses({ ...valid, options: { ...valid.options, fonts: [valid.options.fonts[0], valid.options.fonts[0]] } }, 'INVALID_FONT');
    for (const options of [{ font_size_px: 0 }, { font_size_px: 4097 }, { color: 'red' }, { display: 'other' }, { fonts: null }, { fallback_order: null }]) refuses({ ...negotiate, options }, 'INVALID_REQUEST');
    assert.equal(reply(negotiate).ok, true);
});

test('contract: envelope validation precedes PNG refusal and identity checks', () => {
    refuses({ ...render, output: 'png', options: { fonts: [{}] } }, 'INVALID_REQUEST');
    refuses({ ...render, output: 'png', options: { fallback_order: [1] } }, 'INVALID_REQUEST');
    const resource = { ...font(Buffer.from('bytes')), bytes_base64: 'invalid' };
    refuses({ ...render, output: 'png', options: { fonts: [resource], fallback_order: ['test'] } }, 'UNSUPPORTED_OUTPUT');
    refuses(withFont(Buffer.alloc(0)), 'INVALID_FONT');
    const reduced = reply({ ...negotiate, options: { limits: { source_bytes: 1 } } });
    assert.equal(reduced.result.limits.source_bytes, 1);
});

test('reuse: response ownership, repeated refusal/recovery and bounded memory growth', () => {
    const retained = node.request_json(wire(negotiate));
    const saved = retained.slice();
    // Warm allocator bins with the largest accepted source, byte buffer and font.
    const large = withFont(Buffer.alloc(limits.font_bytes, 65));
    const boundary = new Uint8Array(limits.request_bytes).fill(32);
    boundary.set(wire(parse));
    const run = runtime => {
        refuses(new Uint8Array(limits.request_bytes + 1), 'RESOURCE_LIMIT', runtime);
        refuses({ ...parse, source: 'x'.repeat(limits.source_bytes) }, 'INVALID_SOURCE', runtime);
        assert.equal(reply(boundary, runtime).ok, true);
        assert.equal(reply(large, runtime).ok, true);
        assert.equal(reply(negotiate, runtime).ok, true);
    };
    for (let index = 0; index < 8; index++) run(node);
    // The same WASM as the Node glue's, through the instance the test holds:
    // warmed like the Node one before the memory is read.
    for (let index = 0; index < 8; index++) run(web);
    const before = webMemory.buffer.byteLength;
    for (let index = 0; index < 64; index++) run(web);
    const after = webMemory.buffer.byteLength;
    assert(after <= 268_435_456);
    assert.equal(after, before, 'warm repeated calls must not grow linear memory');
    assert.deepEqual(retained, saved, 'returned bytes must survive later calls');
    assert.throws(() => node.request_json('not bytes'), TypeError);
    console.log(JSON.stringify({ measurement: 'transport budgets', request_bytes: limits.request_bytes, source_bytes: limits.source_bytes, font_bytes: limits.font_bytes, json_depth: limits.json_depth, warm_memory_bytes: before, after_64_cycles_bytes: after, node: process.version }));
});

test('web recipe: generated ES module initializes and returns the same transport envelopes in Node', () => {
    for (const input of [negotiate, parse, render, { ...render, output: 'png' }, '{', Uint8Array.of(0xff)]) {
        assert.deepEqual(reply(input, web), reply(input));
    }
    assert(!readFileSync(join(root, 'web/index.js'), 'utf8').includes('node:'));
});

test('artifacts: exports, declarations, private packages and encoded memory maximum', () => {
    for (const target of ['nodejs', 'web']) {
        const bytes = readFileSync(join(root, target, 'logifos_bg.wasm'));
        const module = new WebAssembly.Module(bytes);
        const exports = WebAssembly.Module.exports(module).map(item => item.name);
        for (const name of ['request_json', 'max_request_bytes', 'memory']) assert(exports.includes(name));
        let offset = 8;
        const read = () => {
            let value = 0;
            for (let shift = 0; shift < 35; shift += 7) {
                const byte = bytes[offset++];
                assert.notEqual(byte, undefined);
                value += (byte & 127) * 2 ** shift;
                if (!(byte & 128)) return value;
            }
            assert.fail('invalid u32 encoding');
        };
        let found = false;
        while (offset < bytes.length) {
            const section = bytes[offset++];
            const length = read();
            const end = offset + length;
            if (section === 5) {
                assert.equal(read(), 1, 'one linear memory');
                assert.equal(read(), 1, '32-bit unshared memory with explicit maximum');
                const minimum = read();
                const maximum = read();
                assert(minimum <= maximum);
                assert.equal(maximum * 65536, 268_435_456);
                found = true;
            }
            offset = end;
        }
        assert(found, 'memory section required');
        const pkg = JSON.parse(readFileSync(join(root, target, 'package.json')));
        assert.equal(pkg.private, true);
        assert.equal(pkg.main, './index.js');
        assert(readFileSync(join(root, target, 'logifos.d.ts'), 'utf8').includes('export function request_json(bytes: Uint8Array | number[]): Uint8Array;'));
        assert(readFileSync(join(root, target, 'THIRD-PARTY-LICENSES.txt'), 'utf8').includes('UNICODE LICENSE V3'));
    }
});

test('native and WASM: identical negotiated versions, limits and typed errors', () => {
    assert(process.env.WASM_NATIVE_CONSUMER, 'native consumer path required');
    for (const input of [negotiate, parse, render, { ...render, output: 'png' }, '{', Uint8Array.of(0xff), { ...negotiate, options: { limits: { source_bytes: 1 } } }, new Uint8Array(limits.request_bytes + 1)]) {
        const native = spawnSync(process.env.WASM_NATIVE_CONSUMER, { input: wire(input), maxBuffer: 1024 * 1024 });
        assert.equal(native.status, 0, native.stderr?.toString());
        assert.deepEqual(JSON.parse(native.stdout), reply(input));
    }
});

test('receipt: rejects changed glue, WASM, versions, missing files and unlisted files', () => {
    assert(process.env.WASM_CONTRACT_DIR, 'contract directory path required');    const scratch = mkdtempSync(join(tmpdir(), 'wasm-receipts-'));
    try {
        const candidate = join(scratch, 'candidate');
        cpSync(root, candidate, { recursive: true });
        const receiptScript = resolve('scripts/wasm-receipt.py');
        const check = expected => {
            const result = spawnSync('python3', [receiptScript, 'check', candidate, process.env.WASM_CONTRACT_DIR], { encoding: 'utf8' });
            assert.equal(result.status, expected, result.stderr);
        };
        check(0);
        for (const name of ['nodejs/logifos.js', 'web/logifos_bg.wasm']) {
            const path = join(candidate, name);
            const saved = readFileSync(path);
            writeFileSync(path, Buffer.concat([saved, Buffer.from('changed')]));
            check(1);
            writeFileSync(path, saved);
        }
        const path = join(candidate, 'receipt.json');
        const original = readFileSync(path);
        const receipt = JSON.parse(original);
        receipt.tools.wasm_bindgen = '0.0.0';
        writeFileSync(path, JSON.stringify(receipt)); check(1);
        writeFileSync(path, original);
        const missing = join(candidate, 'nodejs/logifos.d.ts');
        const saved = readFileSync(missing); rmSync(missing); check(1); writeFileSync(missing, saved);
        writeFileSync(join(candidate, 'extra.txt'), 'unlisted'); check(1);
    } finally {
        rmSync(scratch, { recursive: true, force: true });
    }
});

// A request within the byte limit whose decoded JSON would outgrow the 256 MiB
// linear memory refuses with a typed limit inside the decoder, before the
// allocation (logifos-rs#163), and the instance keeps answering.
test('limit: a huge flat JSON array refuses instead of trapping the instance', () => {
    const dense = encoder.encode('[' + '0,'.repeat((limits.request_bytes - 3) / 2) + '0]');
    refuses(dense, 'RESOURCE_LIMIT');
    assert.equal(reply(negotiate).ok, true);
});
