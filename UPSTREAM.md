# Upstream source

- Project: [DaveGamble/cJSON](https://github.com/DaveGamble/cJSON)
- Release tag: [`v1.7.19`](https://github.com/DaveGamble/cJSON/releases/tag/v1.7.19)
- Tagged commit: `c859b25da02955fef659d658b8f324b5cde87be3`
- Retrieved: 2026-12-14 from `https://github.com/DaveGamble/cJSON/archive/refs/tags/v1.7.19.tar.gz`
- License: MIT; the original `upstream/LICENSE` file is retained verbatim.

The `upstream/` directory is the unmodified release archive with its top-level
directory removed. It is used as the behavioral reference and to build the C
side of the differential tests and benchmarks. The Rust crate does not link to
or include this C code in its library.
