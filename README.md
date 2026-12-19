# Telorite Tests

Mock Telegram Bot API locally to test [Telorite](https://github.com/Telorite/telorite)
handlers without a bot token or a live Telegram connection.

Based on [LasterAlex/teloxide_tests](https://github.com/LasterAlex/teloxide_tests).
The upstream Git history and MIT license are retained.

## Preview for Telorite 0.21

This port targets an exact Telorite release-candidate source revision.
Neither this port nor the Telorite framework revision below is a crates.io release.
The workspace directory and Rust import names remain compatible with existing
`use teloxide::...` and `use teloxide_tests::...` code. Cargo dependency names
are aliases for the Telorite packages; keep compatible dependencies on the
*same* Git source and revision so handler and dependency types match.

```toml
[dependencies]
teloxide = { package = "telorite", git = "https://github.com/Telorite/telorite", rev = "fbcf6245ffff1e72b2b86e57e951098cbc9a913c", features = ["macros"] }

[dev-dependencies]
# Point this at a checkout of the port.
teloxide_tests = { package = "telorite-tests", path = "../telorite-tests/teloxide_tests" }
```

If your bot depends on dptree directly, switch that dependency to
`dptree = { package = "telorite-dptree", version = "=0.6.0" }` or use
`teloxide::dptree`. A registry `dptree` or upstream `teloxide` creates
a different Rust type identity.

## Test a handler

Declare the handler tree once and reuse it in the application and its tests.
Pass the injected `Bot` to helpers; it sends requests only to the mock's
loopback server during dispatch.

```rust
use teloxide::prelude::*;
use teloxide_tests::{MockBot, MockMessageText};

#[tokio::test]
async fn greets_the_sender() {
    let handler = Update::filter_message().endpoint(|bot: Bot, msg: Message| async move {
        bot.send_message("Hello!").chat_id(msg.chat.id).await?;
        Ok::<(), teloxide::RequestError>(())
    });
    let mut mock = MockBot::new(MockMessageText::new().text("Hi"), handler);
    mock.dispatch().await;
    let responses = mock.get_responses();
    assert_eq!(responses.sent_messages[0].text(), Some("Hello!"));
}
```

- Use `mock.dependencies(dptree::deps![state])` to supply application dependencies
  or `mock.me(MockMe::new())` to change the bot's fixture.
- Use `mock.update(...)` and dispatch again to retain the simulated chat state
  while resetting captured responses.
- `read_state()` distinguishes `Ok(None)` from a storage failure. Existing
  assertion helpers fail loudly on storage errors instead of treating them as
  the default dialogue state.
- Error handlers that need to send a message can use
  `MockBot::error_handler_with_bot` for the loopback-configured client.

See the [hello-world](examples/hello_world_bot), [album](examples/album_bot),
[file-download](examples/file_download_bot), and
[dialogue](examples/calculator_bot) examples.

## What the mock does not simulate

The mock implements a [subset of Bot API routes](teloxide_tests/src/server/routes).
It is not a full Telegram server; notably, rich message edits and poll media
are not implemented. Captured multipart uploads preserve their exact bytes;
the download example still uses a dummy response. If handlers open a shared
file, a database connection, or an external HTTP client, supply a test double
or isolate that dependency separately.

Each `MockBot` owns its server and captured state. Dispatch does not change
`TELOXIDE_TOKEN` or `TELOXIDE_API_URL`. Existing tests that reconstruct the
client with `Bot::from_env()` must use the injected client instead.
The mock's default client settings are not a substitute for process-level
network isolation when testing unrelated application code.

## Development

After fetching the pinned public dependencies, run:

```sh
cargo test --locked --offline --workspace
cargo check --locked --offline --manifest-path examples/Cargo.toml --all-targets
```

The example suite includes optional Redis/PostgreSQL integrations. Checking
the targets does not start those services or run the applications. See
[CONTRIBUTING.md](CONTRIBUTING.md).
