<h1 align="center">sazanka.rs</h1>

<p align="center">
  <a href="https://github.com/Essk/ai-contribution-level">
    <img src="https://raw.githubusercontent.com/Essk/ai-contribution-level/main/badges/level-3.svg" alt="AI Contribution">
  </a>
</p>

sazanka.rs serves a directory of static files from one foreground executable.
It streams files, keeps hidden paths and symbolic links unpublished, and can generate a sortable directory index with light and dark themes.
Access logs go to stdout; operational diagnostics go to stderr.

> [!WARNING]
> This project has not reached version 1.0 and may be unstable.
> Its behavior and specifications may change, and upgrades may require manual migration.
> Please keep these limitations in mind when using it.

![Desktop directory index showing different file types and an image thumbnail on hover.](docs/images/desktop-preview.png)

Preview image: [NASA, ESA, and the Hubble SM4 ERO Team](https://science.nasa.gov/image-detail/c69-1/).

## Quick start

Release binaries for macOS Apple silicon and Linux x86_64 GNU are available from [GitHub Releases](https://github.com/craftguild/sazanka.rs/releases/latest).
The installer verifies the downloaded checksum and installs into `~/.local/bin` by default.
It needs POSIX sh, curl and `sha256sum` or `shasum`.

```sh
curl -fsSL https://raw.githubusercontent.com/craftguild/sazanka.rs/main/scripts/install.sh | sh
sazanka_demo=$(mktemp -d)
printf 'Hello from sazanka.rs\n' > "$sazanka_demo/hello.txt"
"$HOME/.local/bin/sazanka" serve --document-root "$sazanka_demo" --enable-index
```

Open the address reported on stderr.
The default listener is `localhost:8080`; press Ctrl-C to stop.
Use `--bind-host 127.0.0.1 --bind-port 0` to select an available IPv4 loopback port.
The installer selects the latest published release; pass `-s -- --bindir /absolute/bin` after `sh` to choose another destination.
Add the destination to PATH to use bare `sazanka` commands.

## System requirements

- macOS on Apple silicon or Linux x86_64 with GNU libc.
- Permission to read the selected document root and bind the selected listener.
- POSIX shell, curl and SHA-256 utilities for the download installer.

The executable needs no Rust, Node.js, Python, remote fonts or external assets at runtime.
See the release notes for the native OS and library versions actually qualified for that release.

## Build requirements

Use Rust/Cargo 1.95.0 (minimum Rust 1.95), Node.js 24, npm, Python 3, Git and tokei 15.0.0.
The repository pins CraftGuild standards v0.6.2 and all common crates to the same full revision.
Dependency and browser preparation is explicit; ordinary builds do not install tools.

```sh
make setup
make build
make check
make acceptance ACCEPTANCE_ARGS='--gate artifact'
```

The release executable is `target/<target-triple>/release/sazanka`.
For debug artifact acceptance, run `make acceptance PROFILE=debug ACCEPTANCE_ARGS='--gate artifact'`.
See [development](docs/guides/development.md) for focused commands and build ownership.

## Usage

```sh
sazanka serve --document-root ./public
sazanka serve --document-root ./downloads --enable-index --bind-host 127.0.0.1 --bind-port 8080
sazanka serve --document-root /srv/www/site --trusted-proxy 127.0.0.1/32 --json
sazanka --version
sazanka sbom
```

GET and HEAD serve exact regular-file paths, with `index.html` taking precedence over generated listings.
Without `--enable-index`, a directory without an index document returns 403.
The index offers sorting through Name, Size and Modified column headings, type-specific file icons, breadcrumbs and keyboard navigation.
Its IBM Plex Mono fonts with Japanese fallback, Lucide SVG icons, CSS and JavaScript are embedded in the executable.

The index provides uncached hover and keyboard-focus previews for JPEG, PNG, GIF, WebP and the first page of PDF files.
A magnifier in the fixed action column marks eligible files; hovering that cell shows a preview above or below the pointer according to available space.
On phones and tablets, tap the magnifier to open a preview sheet from the bottom of the screen.
The action column stays visible while file metadata scrolls; long filenames use one line with an ellipsis.
See [operation](docs/guides/operation.md) for preview limits and failure behavior.

Only peers matching an explicit `--trusted-proxy` CIDR can supply client IP metadata through Cloudflare's client-IP headers.
The default trusts no peers.
Use `--json` for JSON Lines access logs and diagnostics.
See [operation](docs/guides/operation.md) and the [design contract](docs/design.md) for complete behavior.

To uninstall from the default destination:

```sh
curl -fsSL https://raw.githubusercontent.com/craftguild/sazanka.rs/main/scripts/install.sh | sh -s -- --uninstall
```

Pass the same `--bindir /absolute/path` to installation and uninstallation when using a custom destination.

## Known limitations

- HTTP only; authentication, uploads, application execution and TLS termination are outside this server.
- Symbolic links, hidden path components and non-UTF-8 filesystem names are unpublished.
- Directory listings are current observations, rather than atomic filesystem snapshots.
- Previews accept inputs up to 32 MiB and raster images up to 25 million pixels; complex, invalid or unsupported PDF content may not preview.
- A blocked access-log destination backpressures admission; output failure or unsuccessful shutdown flushing exits with failure.
- Body-byte counts measure bytes handed to the HTTP transport, rather than client acknowledgments.

## Community

Use the repository's [issue tracker](https://github.com/craftguild/sazanka.rs/issues) for bugs and questions.
Read [AGENTS.md](AGENTS.md) and the [documentation index](docs/README.md) before contributing.

## Security

Report suspected vulnerabilities privately to [security@progressiveworks.co](mailto:security@progressiveworks.co), with the affected version and reproduction steps.
Do not include credentials or other secrets, and keep sensitive reports out of public issues.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Embedded Tailwind CSS, Lucide icons and IBM Plex fonts retain their respective MIT, ISC and OFL-1.1 notices.
PDF fallback fonts and color profiles retain their BSD-3-Clause and CC0-1.0 notices in the embedded assets and SBOM.
