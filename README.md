<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/assets/brokspace-on-dark.svg">
    <img src=".github/assets/brokspace.svg" alt="Brokspace" height="44">
  </picture>
</p>
# brok-shard-template

A working starting point for a [Brokspace](https://github.com/brokspace/brok) **shard**: a small program
that joins the workspace event bus, reacts to events and publishes new ones.

The example shard is useful on its own: it listens to `file:changed` and publishes a `todo:found` event for
every `TODO`, `FIXME` or `HACK` marker in the changed files.

```text
brok-agent ──file:changed──▶ bus ──▶ brok-shard-template ──todo:found──▶ bus ──▶ anyone subscribed
```

New to shards? The [tutorial](https://github.com/brokspace/brok/blob/staging/docs/shard-tutorial.md) explains each idea; this README is the
short path.

## Pick a language

| Language | Choose it when | You need | Runs on | Start from |
|---|---|---|---|---|
| Rust | You want a native binary, releases for every platform and the SDK | Rust 1.88+ | Linux, macOS, Windows | this repository (below) |
| Python | You want a script with no build step | `python3` 3.8+ | Linux, macOS | [`variants/python`](variants/python) |
| TypeScript | Your team writes TypeScript | Node 22.13+ | Linux, macOS | [`variants/typescript`](variants/typescript) |
| Java | Your team writes Java | JDK 17+ | Linux, macOS | [`variants/java`](variants/java) |

Only Rust has a packaged SDK today (`brok-sdk`). The other variants speak the
[protocol](https://github.com/brokspace/brok-sdk/blob/staging/docs/protocol.md) themselves, with the standard
library only; packaged SDKs are planned in [brok-sdk#37](https://github.com/brokspace/brok-sdk/issues/37). They
do not run on Windows yet: brok starts an `.exe` there, and a script is not one.

Each variant is a complete shard with a hello capability: on `hello-<language>:hello` it publishes
`hello-<language>:greeting`. To start from one:

```sh
git clone --depth 1 https://github.com/brokspace/brok-shard-template
cp -r brok-shard-template/variants/python my-shard     # or typescript, java
```

Then replace `hello-<language>` with your shard's name in `shard.json` (`name`, `entrypoint`, topics and, when
present, `build.artifact`), rename `bin/hello-python` or change the output file in `build.mjs` or `build.sh`,
and write a real `description`. Test it, install it and say hello:

| Language | Test |
|---|---|
| Python | `python3 -m unittest discover -s tests` |
| TypeScript | `node build.mjs && node --test` |
| Java | `sh test.sh` |

```sh
cd ~/my-project && brok init                  # once per project
brok shard install ../my-shard && brok start
brok bus tail 'my-shard:*'                    # leave it running
brok bus emit my-shard:hello '{"name":"Ada"}' # in another terminal
```

## Build your own shard, step by step

You need [brok](https://brokspace.org/docs/getting-started) 0.8 or newer, [Rust](https://rustup.rs) 1.88 or
newer and git.

### 1. Create the project

```sh
brok shard new todo-alerts     # clones this template and renames it everywhere
cd todo-alerts
cargo test
```

Or click **Use this template** on GitHub, then replace `brok-shard-template` in `Cargo.toml`, `shard.json`
and the `BIN` variable of `.github/workflows/release.yml`. Names match `^[a-z][a-z0-9-]{1,63}$`.
`cargo test` fails if the manifest and the code disagree.

Replace the `description` in `shard.json` with one line saying what your shard does and why someone would
install it (`brok shard install` and the shard lists show it). brok does not enforce it yet: rejecting an
empty or default description, and an optional purpose field, are planned in
[brok#417](https://github.com/brokspace/brok/issues/417).

The steps below are for Rust. For Python, TypeScript or Java see [Pick a language](#pick-a-language). A Rust
shard needs neither `variants/` nor `.github/workflows/variants.yml`: delete them.

| File | What you change |
|---|---|
| `src/scanner.rs` | Your logic: plain functions with unit tests, no bus involved. It reads files through `open_without_links`: keep it, a repository can commit a symbolic link to a file outside the workspace. |
| `src/payload.rs` | The events you publish: one struct per topic. |
| `src/main.rs` | The wiring: connect, subscribe, handle events, exit on `system:shutdown`. |
| `shard.json` | Name, description, permissions, topics and how to build. |

#### Choose your shard's license

The template is MIT, and so are the files you copy from it, but the license of your shard is your choice. Before
you publish, replace `LICENSE` with the text of the license you choose, set `license` in `Cargo.toml` and
`shard.json` to its [SPDX identifier](https://spdx.org/licenses/) (the manifest field is required by
brok-shard-check) and rewrite the license section of this README. A variant carries `license` in its
`shard.json` only: set it there and add a `LICENSE` file.

### 2. Run it in a workspace

From a project you can experiment in (any git repository):

```sh
cd ~/my-project
brok init                                   # once per project
brok shard install ../todo-alerts           # shows the permissions and asks before installing
brok start                                  # bus, brok-agent and your shard, in the background
```

In another terminal watch your events:

```sh
brok bus tail 'todo:*'
```

Then trigger the shard, either by editing a file (brok-agent publishes `file:changed`) or by publishing the
event yourself:

```sh
echo '// TODO: try brokspace' >> src/main.rs
brok bus emit file:changed '{"changed":["src/main.rs"],"deleted":[]}'
```

You should see something like:

```text
todo:found from todo-alerts {"line":2,"marker":"TODO","path":"src/main.rs","text":"try brokspace"}
```

### 3. Change it

Edit the code, then reinstall and restart:

```sh
brok shard install ../todo-alerts --force   # --force: same version, new build
brok restart
```

Your shard's log (everything it writes to stderr) is in `logs/todo-alerts.log` of the workspace state (`~/.brokspace/workspaces/<id>/` with brok 0.19 or later, `.brokspace/` before; `brok doctor` prints where). For more detail,
stop the background brok and run `RUST_LOG=debug brok run`.

To make something configurable, read your settings from `brok.yml`:

```yaml
shards:
  todo-alerts:
    settings:
      markers: [TODO, FIXME, XXX]
```

```rust
// In `run()`, after connecting: `settings` is your `shards.<name>.settings` section.
let markers: Vec<String> = client
    .context()
    .settings
    .get("markers")
    .and_then(|value| value.as_array())
    .map(|list| list.iter().filter_map(|m| m.as_str().map(str::to_owned)).collect())
    .unwrap_or_default();
```

To react to other events or publish new ones, change the code **and** `shard.json`: the bus rejects any
topic the manifest does not list (see [Capabilities](#capabilities)).

### 4. Check it

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

### 5. Publish it

1. Make sure `version` in `Cargo.toml` and `shard.json` is the one you release, commit, push, then push a tag with
   the same number: `git tag v0.1.0 && git push --tags`. The release workflow refuses a tag that differs from
   `shard.json`'s `version`.
2. The [trusted release workflow](#the-trusted-release) builds Linux, macOS and Windows binaries, checks the package
   with brok-shard-check, signs it and publishes the release with the binaries and their `.sha256` checksums. Nothing
   is published if a platform fails to build or the check does not pass.
3. Copy the `releases` block from the workflow summary into `shard.json` and commit it.
4. Anyone can now install it. brok downloads the binary for their platform and verifies the checksum, or
   builds from source:

```sh
brok shard install https://github.com/you/todo-alerts --tag v0.1.0
```

### The shard check

`.github/workflows/shard-check.yml` runs [brok-shard-check](https://github.com/brokspace/brok-shard-check) on every pull
request and push to `main`. It builds the checker from source, has a read-only token and no secrets, never uses
`pull_request_target`, and only reports: it tells a reviewer what the checker found, and certifies nothing. The Shard Hub
will accept an attestation only from a workflow that runs on a version tag (a trusted release), so signing is not part of
this workflow. The action is pinned to a commit; review it before you change the pin. How the two workflows
differ is in the [action guide](https://github.com/brokspace/brok-shard-check/blob/staging/docs/action.md).

### The trusted release

`.github/workflows/release.yml` runs only when you push a version tag, never on a pull request. It is the
workflow whose identity the Shard Hub accepts as certifying:

1. `build` compiles every platform with a read-only token and no signing identity.
2. `release` (the only job that can write or sign) lays out the package (`shard.json` and the linux-x86_64
   program), runs brok-shard-check on it with the `public-registry` profile, and signs with GitHub Artifact
   Attestations (Sigstore, keyless, no secrets to set up): SLSA provenance for the package and every binary, the
   checker's statement about the package, and its SBOM.
3. It publishes the GitHub release with the binaries, checksums, `report.json` and `sbom.cdx.json`.

The checker certifies the linux-x86_64 package; the other binaries come from the same commit and workflow and have
their own provenance. Check a downloaded file with `gh attestation verify <file> --repo you/todo-alerts`.

To use it in your shard, rename `BIN` in the file (the `brok shard new` command does it for you) and keep it
unmodified otherwise. If you change the build, keep the job split: signing permissions on the job that builds
your code let a compromised dependency sign in your name. The checker action is pinned to a commit of brok-shard-check,
because it has no release yet; once it has, pin the commit of its tag and keep the version in the comment.
Dependabot (`github-actions`) then proposes updates.

## When something does not work

| You see | Why and what to do |
|---|---|
| `requires brok >=…, this is brok …` | The `brok` range in `shard.json` excludes your version. Widen it. |
| Nothing arrives | Is brok running (`brok status`)? Is the topic in `subscribes_to`? Publish the event with `brok bus emit` to test without brok-agent. |
| A publish or subscribe is rejected | Add the topic to `publishes_to` or `subscribes_to`, reinstall and restart. |
| A variable is empty inside the shard | The environment is scrubbed: list it in `permissions.env`. |
| Your change has no effect | Reinstall with `--force`, then `brok restart`. |

## The manifest (`shard.json`)

```json
{
  "name": "brok-shard-template",
  "version": "0.1.0",
  "description": "Reports TODO, FIXME and HACK markers found in changed files",
  "brok": ">=0.8.0, <1.0.0",
  "entrypoint": "bin/brok-shard-template",
  "runtime": "native",
  "permissions": {
    "filesystem": { "read": ["."], "write": [] },
    "network": false
  },
  "subscribes_to": ["file:changed"],
  "publishes_to": ["todo:found"],
  "build": { "command": ["cargo", "build", "--release", "--locked"], "artifact": "target/release/brok-shard-template" }
}
```

| Field | Meaning |
|---|---|
| `name`, `version` | Identity. `version` is semver and must match `Cargo.toml` (tested). |
| `description` | One line: what the shard does. Optional for brok today, planned to be required ([brok#417](https://github.com/brokspace/brok/issues/417)). |
| `brok` | Compatible runtime versions (semver requirement). |
| `entrypoint` | Executable path inside the installed shard directory; `.exe` is added on Windows when `runtime` is `"native"`. |
| `runtime` | `"native"` for a compiled program (this template). For a script, a command list that brok starts with the entrypoint, such as `["python3"]`, `["node"]` or `["java","-jar"]`; no shell is used and it works on Windows too. See the [shard guide](https://github.com/brokspace/brok/blob/main/docs/shards.md#scripts-and-runtimes). |
| `args` | Extra command line arguments (optional). |
| `permissions` | Capabilities, all denied by default; see below. |
| `subscribes_to` / `publishes_to` | Topic patterns the shard may receive / send. |
| `build` | How to compile from source: a program and its arguments (no shell) plus the produced artifact. |
| `releases` | Prebuilt binaries per platform (`linux-x86_64`, `macos-aarch64`, `windows-x86_64`, ...), each with an `https` URL and a SHA-256. The release workflow prints it; you paste it after the release. |

The schema and its validation rules are documented in
[`brok_sdk::manifest`](https://docs.rs/brok-sdk/latest/brok_sdk/manifest/).

## Capabilities

Shards follow least privilege. Everything not requested is denied, and `brok shard install` shows the list
and asks for consent before installing.

| Capability | Example | Effect |
|---|---|---|
| `filesystem.read` / `write` | `["src/"]` | Workspace relative paths the shard may read / write. Absolute paths and `..` are rejected. |
| `network` | `false` | Whether the shard may open network connections. |
| `process` | `["git"]` | Programs the shard may spawn. |
| `env` | `["*_API_KEY"]` | Environment variables passed through; everything else is scrubbed. `BROK_*` is reserved. |
| `subscribes_to` | `["file:*"]` | Enforced by the bus: other subscriptions are rejected. |
| `publishes_to` | `["todo:found"]` | Enforced by the bus: other publications are rejected. The `system:` namespace is reserved. |

The bus enforces topic permissions on every frame and stamps each event with the authenticated shard name,
so receivers can trust `event.source`.

## Topic naming

Topics look like `namespace:name`: lowercase letters, digits, `-`, `_` and `.`, where a dot creates
sub-topics (`agent:ask.chunk`). Patterns may end with `*`: `todo:*` matches every topic in your namespace,
`agent:ask.*` every sub-topic of `agent:ask`.

- Use your own namespace for your events (`todo:found`, `security:alert`).
- Subscribe to well-known topics from the SDK (`brok_sdk::payload::topics`): `file:changed`,
  `index:updated`, `review:result`, ...
- `system:*` events (such as `system:shutdown`) are delivered to every shard without subscribing.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## License

Licensed under the [MIT license](LICENSE). Unless you explicitly state otherwise, any contribution
intentionally submitted for inclusion in this repository by you shall be licensed under the MIT license, without
any additional terms or conditions.

This is the license of the template itself. The shard you build from it is yours: see
[Choose your shard's license](#choose-your-shards-license).
