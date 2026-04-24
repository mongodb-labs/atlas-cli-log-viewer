# atlas-log-viewer

[![CI](https://github.com/jeroenvervaeke/atlas-cli-log-viewer/actions/workflows/ci.yml/badge.svg)](https://github.com/jeroenvervaeke/atlas-cli-log-viewer/actions/workflows/ci.yml)
[![Version](https://img.shields.io/badge/version-0.0.1-blue)](https://github.com/jeroenvervaeke/atlas-cli-log-viewer/releases)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![Atlas CLI](https://img.shields.io/badge/Atlas_CLI-1.47.0%2B-green)](https://www.mongodb.com/docs/atlas/cli/current/)

An [Atlas CLI](https://www.mongodb.com/docs/atlas/cli/current/) plugin that provides an interactive TUI for downloading and browsing/filtering MongoDB Atlas cluster logs directly from your terminal.

<!-- Add demo GIF here -->

## Features

- **Cluster & host selection** — browse all clusters and hostnames in your project from a single menu
- **Log streaming** — downloads and decompresses logs directly from the Atlas API with a live loading indicator
- **Interactive log table** — scrollable, filterable view of log entries
- **Entry detail view** — expand any log entry to inspect its full structured content
- **Keyboard-driven** — navigate entirely from the keyboard; contextual help shown in-app

## Prerequisites

- Atlas CLI `1.47.0` or higher
- A configured Atlas CLI profile with valid credentials (`atlas auth login`)

## Installation

```sh
atlas plugin install jeroenvervaeke/atlas-cli-log-viewer
```

## Usage

As an Atlas CLI plugin:

```sh
atlas log-viewer
```

Or as a standalone binary:

```sh
atlas-log-viewer
```

## Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for build instructions, how to run tests, and the snapshot testing workflow.

## License

MIT — see [LICENSE](LICENSE).
