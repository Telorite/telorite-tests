use std::sync::{Arc, Mutex};

use teloxide::{
    dispatching::{UpdateFilterExt, UpdateHandler},
    dptree::deps,
    prelude::*,
};
use teloxide_tests::{MockBot, MockMessageText};

type HandlerError = Box<dyn std::error::Error + Send + Sync>;
type Dialogue = Arc<Mutex<Vec<String>>>;

async fn command_handler(bot: Bot, msg: Message, dialogue: Dialogue) -> Result<(), HandlerError> {
    let (command, argument) = msg
        .text()
        .unwrap_or_default()
        .split_once(' ')
        .unwrap_or_else(|| (msg.text().unwrap_or_default(), ""));
    let text = match command {
        "/repeat" => argument.to_owned(),
        "/help" => "Available commands: /repeat, /help, /ask, /reset".to_owned(),
        "/ask" => {
            dialogue.lock().unwrap().push(argument.to_owned());
            "Hi".to_owned()
        }
        "/reset" => {
            dialogue.lock().unwrap().clear();
            "Chat reset successfully".to_owned()
        }
        _ => return Ok(()),
    };
    bot.send_message(text).chat_id(msg.chat.id).await?;
    Ok(())
}

#[tokio::test]
async fn downstream_handlers_and_mocks_share_one_dependency_identity() {
    // The mock server is a local HTTP server. The consumer injects in-memory state
    // rather than using a real database or a model client.
    let handler: UpdateHandler<HandlerError> =
        teloxide::dptree::entry().branch(Update::filter_message().endpoint(command_handler));
    let state: Dialogue = Arc::default();
    for (command, expected, state_len) in [
        ("/repeat hola", "hola", 0),
        (
            "/help",
            "Available commands: /repeat, /help, /ask, /reset",
            0,
        ),
        ("/ask Write exactly: Hi", "Hi", 1),
        ("/reset", "Chat reset successfully", 0),
    ] {
        let mut mock = MockBot::new(MockMessageText::new().text(command), handler.clone());
        mock.dependencies(deps![state.clone()]);
        mock.dispatch().await;
        let responses = mock.get_responses();
        assert_eq!(responses.sent_messages.len(), 1, "{command}");
        assert_eq!(
            responses.sent_messages[0].text(),
            Some(expected),
            "{command}"
        );
        assert_eq!(state.lock().unwrap().len(), state_len, "{command}");
    }
}
