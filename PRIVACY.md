# Privacy-minimal public leaderboard fork

This fork keeps truthful public token and cost rankings while minimizing the
submission payload. The submit path fails closed if an unreviewed JSON key is
added.

## Submitted

- GitHub-linked Tokens account authentication
- One random, stable opaque device ID per computer
- Generic device name: `Private device`
- Contribution date, per-day token total, and per-day estimated cost
- Canonical model ID
- Overall token and estimated-cost summaries required by the public API

Dates and a stable device ID are unavoidable for correct day/week/month
rankings and for aggregating independently logged-in computers. The service and
its CDN can also observe the connection source IP and ordinary HTTPS metadata.

## Replaced or omitted

- Original client name is replaced with `synthetic`
- Message counts and activity intensity are set to zero
- Token categories are collapsed into the required `input` field
- Generated timestamp is blank and year summaries are empty
- Hostname, custom device label, provider, MCP names, session/work time,
  parser provenance, client manifest, and token-category detail are omitted
- Repository-star checks, automatic Cursor sync, post-submit cache warming,
  redirects, and custom API destinations are disabled
- `--replace` is disabled because it requires client provenance
- Tokenless cost rows fail closed because the synthetic-client schema cannot
  represent them without corrupting totals

## Network and pricing

`tokens login`, `tokens submit`, `tokens serve`, and autosubmit use the pinned
`https://tokens.ci` destination with redirects disabled. Submit pricing is
computed from the bundled LiteLLM snapshot and never fetches pricing at
runtime.

The bundled pricing snapshot is a field-minimized derivative of:

- Repository: `BerriAI/litellm`
- Commit: `e411d637b350c5403ed55627e8d38a6fbf963c2c`
- Source file: `model_prices_and_context_window.json`
- Source SHA-256:
  `332c18a92f485fb181dfc90ae8f9151f178619d1095b9fe7941102c0569b45e1`
- Bundled minimized SHA-256:
  `a787035068a714b2ccfb0e30719a4863a65c51bd9f050d3984bb41105c54f722`

Other explicitly invoked upstream commands, such as provider usage or Cursor
sync commands, may contact their named services; they are not part of
background submission.

## Verification

Run `tokens submit --dry-run` before every first real submission. It prints the
exact audited JSON without requiring login or making a submission request.

Each computer must keep a distinct device ID. If the same session logs are
copied to both computers, the public service cannot deduplicate them across
device buckets.
