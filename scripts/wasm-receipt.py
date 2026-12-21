#!/usr/bin/env python3
"""Build/check an exact source, contract, glue and WASM receipt (stdlib only)."""
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
FILES = {"logifos.js", "logifos.d.ts", "logifos_bg.wasm", "logifos_bg.wasm.d.ts",
         "index.js", "index.d.ts", "package.json", "LICENSE.txt", "THIRD-PARTY-LICENSES.txt"}
CONTRACTS = ("request.schema.json", "response.schema.json", "pins.json")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sources():
    paths = [ROOT / name for name in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "LICENSE.txt", "deny.toml")]
    paths += sorted((ROOT / "crates").rglob("Cargo.toml"))
    paths += sorted((ROOT / "crates").rglob("*.rs"))
    paths += sorted((ROOT / "vendor").rglob("Cargo.toml"))
    paths += sorted((ROOT / "vendor").rglob("*.rs"))
    paths += [ROOT / name for name in ("scripts/build-wasm.sh", "scripts/check-wasm.sh",
              "scripts/wasm-receipt.py", "crates/logifos-wasm/tests/transport.mjs",
              "crates/logifos-wasm/README.md")]
    return {str(path.relative_to(ROOT)): digest(path) for path in paths}


def artifact_hashes(output):
    result = {}
    if {path.name for path in output.iterdir()} != {"nodejs", "web", "receipt.json"}:
        raise ValueError("unexpected/missing artifact root files")
    for target in ("nodejs", "web"):
        directory = output / target
        if {path.name for path in directory.iterdir()} != FILES:
            raise ValueError("unexpected/missing artifact files: " + target)
        for name in sorted(FILES):
            path = directory / name
            if path.is_symlink() or not path.is_file():
                raise ValueError("artifact must be a regular file")
            result[target + "/" + name] = digest(path)
    return result


def pins():
    lock = (ROOT / "Cargo.lock").read_text()
    match = re.search(r'\[\[package\]\]\nname = "wasm-bindgen"\nversion = "([^"]+)"', lock)
    if not match or match[1] != "0.2.130":
        raise ValueError("lockfile bindgen mismatch")
    compiler = subprocess.check_output(
        ["rustup", "run", "1.95.0", "rustc", "--version"], text=True).strip()
    if not compiler.startswith("rustc 1.95.0 "):
        raise ValueError("WASM compiler mismatch")
    return {"rust": "1.95.0", "wasm_bindgen": match[1], "target": "wasm32-unknown-unknown",
            "memory_maximum_bytes": 268_435_456, "profile": "release"}


def dependency_notices():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--offline", "--format-version", "1"], cwd=ROOT))
    notices = []
    for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        if package["source"] is None:
            continue
        label = package["name"] + " " + package["version"]
        for license, text, standard, reason in package_notices(package):
            if not standard:
                notices.append(label + f" ({license})\n" + text)
                continue
            authors = ", ".join(package.get("authors") or [])
            notes = [f"({license}, declared; the package ships no license text)"]
            if reason:
                notes.append(reason)
            if authors:
                notes.append("Manifest authors: " + authors)
            notices.append("\n".join([label + " " + notes[0]] + notes[1:]) + "\n" + text)
    return "\n\n".join(notices) + "\n"


# A license file is recognized by phrases of its own text, the most specific
# first: the Unicode and Zlib texts also grant permission freely.
LICENSES = (
    ("Unicode-3.0", ("UNICODE LICENSE V3",)),
    ("Apache-2.0", ("Apache License", "Version 2.0, January 2004")),
    ("BSD-3-Clause", ("Redistribution and use in source and binary forms", "Neither the name of")),
    ("BSD-2-Clause", ("Redistribution and use in source and binary forms", "Redistributions in binary form must reproduce the above copyright")),
    ("Zlib", ("This software is provided 'as-is'",)),
    ("MIT", ("Permission is hereby granted, free of charge",)),
)
# Of the licenses joined by OR in a declaration, one notice is carried: the
# first of these the package provides. BSD-3-Clause leads by the owner's policy.
PREFERENCE = ("BSD-3-Clause", "BSD-2-Clause", "MIT", "Zlib", "Apache-2.0", "Unicode-3.0")

BSD_3_CLAUSE = """Redistribution and use in source and binary forms, with or without \
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, \
this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, \
this list of conditions and the following disclaimer in the documentation \
and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its \
contributors may be used to endorse or promote products derived from \
this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" \
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE \
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE \
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE \
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR \
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF \
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS \
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN \
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) \
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE \
POSSIBILITY OF SUCH DAMAGE.
"""

BSD_2_CLAUSE = """Redistribution and use in source and binary forms, with or without \
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, \
this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, \
this list of conditions and the following disclaimer in the documentation \
and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" \
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE \
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE \
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE \
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR \
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF \
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS \
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN \
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) \
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE \
POSSIBILITY OF SUCH DAMAGE.
"""

MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy \
of this software and associated documentation files (the "Software"), to deal \
in the Software without restriction, including without limitation the rights \
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell \
copies of the Software, and to permit persons to whom the Software is \
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all \
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR \
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, \
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE \
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER \
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, \
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE \
SOFTWARE.
"""

# The standard text carried for a package that declares the license and
# ships no license text; anything else needs the package's own file.
STANDARD_TEXTS = {"MIT": MIT, "BSD-3-Clause": BSD_3_CLAUSE, "BSD-2-Clause": BSD_2_CLAUSE}


def recognized(text):
    for license, phrases in LICENSES:
        if all(phrase in text for phrase in phrases):
            return license
    return None


def declared_parts(expression):
    """A license expression as a conjunction of alternatives: `(A OR B)/C AND D` is `[[A, B, C], [D]]`."""
    flat = expression.replace("(", " ").replace(")", "").replace("/", " OR ")
    flat = re.sub(r"\s+WITH\s+\S+", "", flat or "")
    parts = [[alternative.strip() for alternative in re.split(r"\s+OR\s+", part)]
             for part in re.split(r"\s+AND\s+", flat)]
    return [[alternative for alternative in alternatives if alternative] for alternatives in parts]


def package_notices(package):
    """`(license, text, standard, reason)` notices for one dependency: the text
    it ships, under the license it declares. A package that ships no license
    text gets the standard text of the license it declares, where there is
    one, and the notice says why; text nobody recognizes still refuses."""
    name = package["name"] + " " + package["version"]
    directory = Path(package["manifest_path"]).parent
    shipped, placeholders = [], []
    for path in sorted(directory.iterdir()):
        if not (path.is_file() and path.name[:7].upper() in ("LICENSE", "LICENCE")):
            continue
        text = path.read_text()
        # A crate keeps a symlink as a file holding the target path.
        if re.fullmatch(r"\.{1,2}/[\w.-]+", text.strip()):
            placeholders.append(f"{path.name} holds only the path {text.strip()}")
        else:
            shipped.append((recognized(text), path.name, text))
    texts = {}
    for license, file, text in shipped:
        if license is not None and license not in texts:
            texts[license] = text
    parts = declared_parts(package.get("license") or "")
    if not texts:
        if shipped:
            raise ValueError("unrecognized license files for " + name + ": "
                             + ", ".join(file for _, file, _ in shipped))
        reason = "; ".join(placeholders) or None
        if not parts:
            raise ValueError("missing dependency license notice: " + name
                             + " (declares no license and ships no license text)")
        notices = []
        for alternatives in parts:
            license = next((a for a in PREFERENCE if a in alternatives and a in STANDARD_TEXTS), None)
            if license is None:
                raise ValueError("missing dependency license notice: " + name
                                 + " (declares " + " AND ".join(" OR ".join(p) for p in parts)
                                 + " and ships no license text)")
            notices.append((license, STANDARD_TEXTS[license], True, reason))
        return notices
    chosen = []
    for alternatives in parts:
        license = next((a for a in PREFERENCE if a in alternatives and a in texts), None)
        if license is not None:
            chosen.append((license, texts[license], False, None))
    return chosen or [(license, text, False, None) for license, text in texts.items()]


def prepare(output):
    notices = dependency_notices()
    for target in ("nodejs", "web"):
        directory = output / target
        package = {"name": "@logifos/wasm-transport", "version": "0.1.0", "private": True,
                   "license": "MIT", "type": "commonjs" if target == "nodejs" else "module",
                   "main": "./index.js", "types": "./index.d.ts",
                   "exports": {".": {"types": "./index.d.ts", "default": "./index.js"}},
                   "files": sorted(FILES - {"package.json"})}
        (directory / "package.json").write_text(json.dumps(package, indent=2) + "\n")
        (directory / "LICENSE.txt").write_bytes((ROOT / "LICENSE.txt").read_bytes())
        (directory / "THIRD-PARTY-LICENSES.txt").write_text(notices)
        # Reject huge JS arrays before bindgen copies the complete input. The
        # refusal still comes from the same Rust facade using a bounded probe.
        body = '''function checked(bytes) {
    if (!(bytes instanceof Uint8Array)) throw new TypeError('expected Uint8Array');
    if (bytes.byteLength > wasm.max_request_bytes()) {
        return wasm.request_json(new Uint8Array(wasm.max_request_bytes() + 1));
    }
    return wasm.request_json(bytes);
}
'''
        if target == "nodejs":
            body = "const wasm = require('./logifos.js');\n" + body + "exports.request_json = checked;\nexports.max_request_bytes = wasm.max_request_bytes;\n"
            declarations = "export { max_request_bytes, request_json } from './logifos';\n"
        else:
            body = "import init, * as wasm from './logifos.js';\n" + body + "export { init as default };\nexport { checked as request_json };\nexport const max_request_bytes = wasm.max_request_bytes;\n"
            declarations = "export { default, max_request_bytes, request_json } from './logifos';\n"
        (directory / "index.js").write_text(body)
        (directory / "index.d.ts").write_text(declarations)
    # The receipt has no timestamp or mutable branch/ref claims.
    receipt = {"receipt_version": 1, "qualification": "transport-only",
               "abi_version": 1, "schema_version": 1, "tools": pins(),
               "source_sha256": sources(),
               "contracts_sha256": {name: digest(CONTRACT_DIR / name) for name in CONTRACTS}}
    (output / "receipt.json").write_text("{}\n")
    receipt["artifacts_sha256"] = artifact_hashes(output)
    (output / "receipt.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")


def check(output):
    receipt = json.loads((output / "receipt.json").read_text())
    expected = {"receipt_version": 1, "qualification": "transport-only", "abi_version": 1,
                "schema_version": 1, "tools": pins(), "source_sha256": sources(),
                "contracts_sha256": {name: digest(CONTRACT_DIR / name) for name in CONTRACTS},
                "artifacts_sha256": artifact_hashes(output)}
    if receipt != expected:
        raise ValueError("receipt does not match exact sources, contracts, tools or artifacts")
    for target in ("nodejs", "web"):
        if (output / target / "logifos_bg.wasm").read_bytes()[:8] != b"\x00asm\x01\x00\x00\x00":
            raise ValueError("invalid WASM magic/version")
    print("receipt: exact source/lock/toolchain/contracts and 18 artifact hashes OK")


if __name__ == "__main__":
    try:
        if len(sys.argv) != 4 or sys.argv[1] not in ("create", "check"):
            raise ValueError("usage: wasm-receipt.py create|check ARTIFACT_DIRECTORY CONTRACT_DIRECTORY")
        output = Path(sys.argv[2]).resolve()
        CONTRACT_DIR = Path(sys.argv[3]).resolve()
        if sys.argv[1] == "create":
            prepare(output)
        else:
            check(output)
    except (OSError, ValueError, KeyError) as error:
        print("receipt refused: " + str(error), file=sys.stderr)
        sys.exit(1)
