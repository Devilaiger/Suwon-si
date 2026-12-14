# DeepSeek Harness — source import record

This directory contains Suwon-si's import of the upstream DeepSeek Harness engine source.
The development build uses this source for the built-in engine. The Windows package is pending.

## Provenance

| Field | Value |
| --- | --- |
| Upstream | <https://github.com/deepseek-ai/deepseek-harness> |
| Pinned commit | `741a7ae1a55f760398cf93ae3fd9dbd97cb07e90` |
| Pinned tag | `dsh-v0.3.0-alpha.1` |
| Package version | `@deepseek-ai/dsh` `0.3.0-alpha.1` |
| License | MIT — `<https://github.com/deepseek-ai/deepseek-harness/blob/741a7ae1a55f760398cf93ae3fd9dbd97cb07e90/LICENSE>` |
| License file in tree | `third_party/deepseek-harness/LICENSE` |
| Third-party notices | `third_party/deepseek-harness/THIRD_PARTY_NOTICES.md` (upstream-generated; lists every direct dependency, the vendored `vendor/` source, and the bundled Python distributions) |
| Imported | 2026-12-13 |
| Import method | `git archive` from a local clone of the pinned commit — no file was hand-edited |

The upstream project is an explicit developer preview. It states that breaking
changes will occur. The pin above is the revision this import was taken from and
is the revision every engine artifact in this repository was built from.

## Reproducing the import

```sh
git clone https://github.com/deepseek-ai/deepseek-harness
cd deepseek-harness
git checkout 741a7ae1a55f760398cf93ae3fd9dbd97cb07e90
git archive --format=tar 741a7ae1a55f760398cf93ae3fd9dbd97cb07e90 \
  packages apps native vendor python scripts patches benchmarks website docs snapshots \
  package.json pnpm-lock.yaml pnpm-workspace.yaml \
  tsconfig.base.json tsconfig.base.client.json tsconfig.json tsconfig.host.json \
  tsconfig.client.json tsconfig.node.base.json tsdown.config.ts \
  vitest.config.ts vitest.shared.ts \
  .oxlintrc.json .oxlintrc.staged.json .jscpd.json .editorconfig .gitattributes .rgignore \
  LICENSE THIRD_PARTY_NOTICES.md README.md AGENTS.md CLAUDE.md SAFETY.md \
  Makefile lefthook.yml pytest.ini \
  | tar -x -C <repo>/third_party/deepseek-harness
```

## Import scope

**Imported** — `packages/` (all workspace packages), `apps/` (all applications),
`native/`, `vendor/` (vendored upstream dependencies), `python/`, `scripts/`,
`patches/`, `benchmarks/`, `website/`, `docs/`, `snapshots/`, and the root build
manifests, lockfile, license and notices.

**Excluded** — `.github/` (upstream CI definitions), `.gitlab-ci.yml`,
`.agents/` and `.claude/` (upstream contributor agent configuration).

The excluded paths are CI and contributor tooling. Nothing in the build,
runtime, or test surface reads them. `snapshots/` and `docs/` **are** imported:
`apps/cli/tests/profiles/acp/cordis.yml` is a symbolic link into `snapshots/`,
and the upstream build orchestrator stages `docs/` when it runs.

Environments use `node` `^24.22.3 || >=26.13.1`, `pnpm` `11.28.5`
(`packageManager` in the root manifest), and Python `3.11+`.

## Verification

Each imported file was hashed as a Git blob and compared against the pinned
commit's blob for the same path.

```
upstream blobs in scope : 21452
present in import        : 21452 / 21452
content identical to blob: 21438
verified content bytes   : 164.2 MB
```

The 14 remaining differences are deliberate and reproducible:

| Count | Cause |
| --- | --- |
| 11 | Upstream tracked **symbolic links** materialized as regular files holding the target's content. Windows cannot create the upstream links directly, and `git archive` cannot materialize them. Affected: `CLAUDE.md`, `packages/CLAUDE.md`, `vendor/CLAUDE.md`, `apps/cli/tests/profiles/acp/cordis.yml`, `apps/desktop/.env.linux.example`, and five `snapshots/**` expected-output files. |
| 3 | Upstream `.gitattributes` specifies `*.cmd text eol=crlf`. The upstream blob stores LF; the import carries the CRLF working-tree form, which is what Windows executes. |

One upstream path contains a non-ASCII filename
(`snapshots/web/present/workspace.expected/说明.txt`). `git archive` escapes it in
octal, so it was restored directly from the pinned blob.

## Dependency lockfile

`pnpm-lock.yaml` is **byte-identical** to the pinned upstream lockfile. The import
was installed with:

```sh
CI=true pnpm install --frozen-lockfile
```

`--frozen-lockfile` succeeds, which proves the import and the lockfile describe
the same dependency graph. `CI=true` is required: the upstream `postinstall`
script (`scripts/install-lefthook.mjs`) otherwise installs upstream git hooks into
whatever repository contains this directory — which would be Suwon-si itself.

Upstream patches for third-party packages are preserved in `patches/` and are
applied by the lockfile's `patchedDependencies`.

## Local modifications

The first-party supervisor, provider composition, and SDK client live in
`backend/suwon_engine/`. The vendored source retains its separate provenance.

Changes to upstream files are not permitted. Where the engine needs behaviour the
upstream source does not expose, the change is expressed as a first-party plugin
and a Suwon-si-owned profile patch, so the vendored upstream files stay byte-identical
to the pinned commit and upstream updates can be re-imported deliberately.

## Third-party software

Everything the engine links against is covered by the upstream
`THIRD_PARTY_NOTICES.md` and the pinned `pnpm-lock.yaml`. The upstream
`vendor/` directory carries its own license files, which are imported with it.
Suwon-si does not modify any third-party license, and `pnpm licenses list`
resolves the full npm closure from the pinned lockfile.

## Independent Windows verification

The import contains 21,452 files and 21,438 exact pinned blobs before Git's
line-ending normalization. The checked-in source includes the 12 pinned
example configuration and snapshot files that local ignore rules would
otherwise skip.
`CI=true pnpm install --frozen-lockfile --offline` passed. With
`DSH_CLIENT_COMMIT_HASH` set to the upstream pin, the artifact build passed
all nine gates on retry after a generated DevTools directory rename failed.
