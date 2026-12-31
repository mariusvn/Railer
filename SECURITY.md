# Security

Only the latest release is maintained.

Please do not describe a vulnerability in a public issue. Use **Report a vulnerability** in the [Security tab](https://github.com/mariusvn/Railer/security) of the repository. If the button is missing, open an issue that only asks for a private contact, without details.

## What the game does on the network

- **The installer** downloads the game from the releases of this repository, and checks the SHA-256 of each file.
- **Nothing while you play.**
- **The editor** downloads real data only when you confirm an import. It lists the servers first. They receive the chosen area and your IP address.
- **The control interface**, made for tests, listens on `127.0.0.1:4777`, so only on your own computer. It is off in release builds unless the game is started with `--control`. It refuses requests that come from web pages.
