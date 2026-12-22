# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

- Point the logifos crate readme at the repository README
- Accept alt_text speech and mark the SVG root an accessible image
- Add the batch op: many parse/render items under one options block
- Bound wire error messages to 1024 UTF-16 units
- Fix the latex test warnings and raise the WASM memory ceiling to 256 MiB
- Accept format latex on the parse op
- Rename the facade to logifos and open the crates for crates.io publishing
- Add Rust repository hooks and contribution policies
- Bootstrap the logifos-rs workspace