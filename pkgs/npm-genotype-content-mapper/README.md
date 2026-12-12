# Genotype TypeScript content mapper

Install `@genotype-lang/content-mapper` alongside TypeScript 7.1 RC. Register it at the top level of `tsconfig.json`:

```json
{
  "contentMappers": [{ "package": "@genotype-lang/content-mapper" }]
}
```

Use `import type { Message } from "./message.type"` in your TypeScript code. Run `tsc --noEmit --runExternalCode` to check it, or use the workspace TypeScript version in a trusted editor workspace. No CLI, generated declarations, or runtime loader is required. The published package contains the Genotype parser and TypeScript renderer as WebAssembly.

The mapper works on the source text supplied by TypeScript, including unsaved edits. It uses the default types target and does not read `genotype.toml`. Use named imports instead of multiple wildcard imports in one schema.

**Developing the mapper:** From this directory in a workspace with dependencies installed, `npm run build` builds the bundled compiler (requires `wasm-pack` and Rust's `wasm32-unknown-unknown` target). In `test/`, run `npm install` and `npm test` to exercise a consumer with the pinned TypeScript RC. This packaging step is not part of building a consuming project.
