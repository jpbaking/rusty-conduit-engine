# TODO

- **Host overrides (dev/test DNS override plus port forward).** Map a requested name to
  another dial target, optionally with an `http://` or `https://` scheme for the upstream
  leg (`app.test=http://192.168.0.123:8888`), applied after routing and before the dial, in
  every product. Design and decisions: `docs/HOST-OVERRIDES.md`. Next: plan the
  cross-repo work (engine release first, then the three CLIs, the GUI, and workspace docs).

- **Publishing to crates.io.** Consumers depend on the engine through a pinned git tag
  (`tag = "vX.Y.Z"`). Publishing to crates.io would replace those git dependencies; decide
  whether to publish or keep git tags.
- **Breaking cleanup (pair with the next major CLI release, `v3.0.0`):** optionally rename the
  `blocked_web_in_mitm` SOCKS access-log status (`web_guard::BLOCKED_STATUS`) to `blocked_web`,
  since SOCKS web blocking is now standalone; breaking for log parsers.
