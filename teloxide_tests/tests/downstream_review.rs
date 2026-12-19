use teloxide::{
    prelude::*,
    requests::HasPayload,
    types::{LabeledPrice, MessageEntity, MessageId, ReplyParameters, ThreadId},
};
use teloxide_tests::{
    server::SendMessageInvoiceBody, MockBot, MockMessageText, MockSupergroupChat,
};

fn invoice() -> serde_json::Value {
    let request = Bot::new("123456:mock").send_invoice(
        ChatId(42),
        "Order",
        "Example",
        "item",
        "USD",
        [LabeledPrice {
            label: "Item".into(),
            amount: 100,
        }],
    );
    serde_json::to_value(request.payload_ref()).unwrap()
}

#[test]
fn invoice_control_without_optional_metadata() {
    serde_json::from_value::<SendMessageInvoiceBody>(invoice()).unwrap();
}

#[test]
fn invoice_photo_metadata_is_numeric() {
    let request = Bot::new("123456:mock")
        .send_invoice(
            ChatId(42),
            "Order",
            "Example",
            "item",
            "USD",
            [LabeledPrice {
                label: "Item".into(),
                amount: 100,
            }],
        )
        .photo_url("https://example.org/item.png".parse().unwrap())
        .photo_size(512)
        .photo_width(32)
        .photo_height(16);
    let value = serde_json::to_value(request.payload_ref()).unwrap();
    assert_eq!(value["photo_width"], 32);
    let body = serde_json::from_value::<SendMessageInvoiceBody>(value).unwrap();
    assert_eq!(
        (body.photo_size, body.photo_width, body.photo_height),
        (Some(512), Some(32), Some(16))
    );
}

#[test]
fn invoice_preserves_wide_tips_from_native_setters() {
    let request = Bot::new("mock-fixture:token")
        .send_invoice(
            ChatId(42),
            "Order",
            "Example",
            "item",
            "USD",
            [LabeledPrice {
                label: "Item".into(),
                amount: 100,
            }],
        )
        .max_tip_amount(4_294_967_297_u64)
        .suggested_tip_amounts([1_u64, 4_294_967_296_u64]);
    let response: SendMessageInvoiceBody =
        serde_json::from_value(serde_json::to_value(request.payload_ref()).unwrap()).unwrap();
    assert_eq!(response.max_tip_amount, Some(4_294_967_297));
    assert_eq!(
        response.suggested_tip_amounts.as_deref(),
        Some(&[1, 4_294_967_296][..])
    );
}

#[tokio::test]
async fn missing_reply_target_can_be_optional_in_same_chat() {
    let handler = Update::filter_message().endpoint(|bot: Bot, msg: Message| async move {
        bot.send_message("fallback")
            .chat_id(msg.chat.id)
            .reply_parameters(ReplyParameters::new(MessageId(98_765)).allow_sending_without_reply())
            .await?;
        Ok::<(), teloxide::RequestError>(())
    });
    let mut mock = MockBot::new(MockMessageText::new().text("request"), handler);
    mock.dispatch().await;
    let responses = mock.get_responses();
    assert_eq!(responses.sent_messages.len(), 1);
    assert!(responses.sent_messages[0].reply_to_message().is_none());
}

#[tokio::test]
async fn thread_survives_round_trip() {
    let handler = Update::filter_message().endpoint(|bot: Bot, msg: Message| async move {
        bot.send_message("topic")
            .chat_id(msg.chat.id)
            .message_thread_id(ThreadId(MessageId(7)))
            .await?;
        Ok::<(), teloxide::RequestError>(())
    });
    let input = MockMessageText::new()
        .chat(MockSupergroupChat::new().build())
        .text("request");
    let mut mock = MockBot::new(input, handler);
    mock.dispatch().await;
    let responses = mock.get_responses();
    assert_eq!(
        responses.sent_messages_text[0]
            .bot_request
            .message_thread_id,
        Some(7)
    );
    assert_eq!(
        responses.sent_messages[0].thread_id,
        Some(ThreadId(MessageId(7)))
    );
}

#[tokio::test]
async fn edit_only_entities_changes_the_message() {
    let handler = Update::filter_message().endpoint(|bot: Bot, msg: Message| async move {
        let sent = bot.send_message("abc").chat_id(msg.chat.id).await?;
        bot.edit_message_text(msg.chat.id, sent.id, "abc")
            .entities([MessageEntity::bold(0, 3)])
            .await?;
        Ok::<(), teloxide::RequestError>(())
    });
    let mut mock = MockBot::new(MockMessageText::new().text("request"), handler);
    mock.dispatch().await;
    let responses = mock.get_responses();
    assert_eq!(responses.sent_messages.len(), 1);
    assert_eq!(responses.edited_messages_text.len(), 1);
    assert_eq!(
        responses.edited_messages_text[0]
            .message
            .entities()
            .unwrap(),
        &[MessageEntity::bold(0, 3)]
    );
}

#[tokio::test]
async fn reply_fallback_is_strict_except_explicit_same_chat_opt_in() {
    let handler = Update::filter_message().endpoint(|bot: Bot, msg: Message| async move {
        use teloxide::types::InputFile;
        let absent = MessageId(98_765);
        for allow in [None, Some(false)] {
            let mut params = ReplyParameters::new(absent);
            params.allow_sending_without_reply = allow;
            assert!(bot
                .send_message("strict")
                .chat_id(msg.chat.id)
                .reply_parameters(params)
                .await
                .is_err());
        }
        let other_chat = ReplyParameters::new(absent)
            .chat_id(ChatId(msg.chat.id.0 + 1).into())
            .allow_sending_without_reply();
        assert!(bot
            .send_message("other chat")
            .chat_id(msg.chat.id)
            .reply_parameters(other_chat)
            .await
            .is_err());

        let existing = bot
            .send_message("actual reply")
            .chat_id(msg.chat.id)
            .reply_parameters(ReplyParameters::new(msg.id))
            .await?;
        assert_eq!(existing.reply_to_message().unwrap().id, msg.id);

        let optional_photo = bot
            .send_photo(InputFile::memory(b"sample".to_vec()))
            .chat_id(msg.chat.id)
            .reply_parameters(ReplyParameters::new(absent).allow_sending_without_reply())
            .await?;
        assert!(optional_photo.reply_to_message().is_none());
        Ok::<(), teloxide::RequestError>(())
    });
    let mut mock = MockBot::new(MockMessageText::new().text("request"), handler);
    mock.dispatch().await;
    assert_eq!(mock.get_responses().sent_messages.len(), 2);
}

#[tokio::test]
async fn text_edit_with_same_entities_is_still_unchanged() {
    let handler = Update::filter_message().endpoint(|bot: Bot, msg: Message| async move {
        let entity = MessageEntity::bold(0, 3);
        let sent = bot
            .send_message("abc")
            .chat_id(msg.chat.id)
            .entities([entity.clone()])
            .await?;
        let error = bot
            .edit_message_text(msg.chat.id, sent.id, "abc")
            .entities([entity])
            .await
            .unwrap_err();
        assert!(matches!(
            error,
            teloxide::RequestError::Api(teloxide::ApiError::MessageNotModified)
        ));
        let cleared = bot.edit_message_text(msg.chat.id, sent.id, "abc").await?;
        assert!(cleared.entities().unwrap_or_default().is_empty());
        Ok::<(), teloxide::RequestError>(())
    });
    let mut mock = MockBot::new(MockMessageText::new(), handler);
    mock.dispatch().await;
    assert_eq!(mock.get_responses().edited_messages_text.len(), 1);
}
