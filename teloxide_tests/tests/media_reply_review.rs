use teloxide::{
    prelude::*,
    types::{InputFile, MessageId, ThreadId},
};
use teloxide_tests::{MockBot, MockMessageText, MockSupergroupChat};

#[tokio::test]
async fn photo_keeps_the_requested_topic() {
    let handler = Update::filter_message().endpoint(|bot: Bot, msg: Message| async move {
        bot.send_photo(InputFile::memory(b"sample".to_vec()))
            .chat_id(msg.chat.id)
            .message_thread_id(ThreadId(MessageId(7)))
            .await?;
        Ok::<(), teloxide::RequestError>(())
    });
    let input = MockMessageText::new().chat(MockSupergroupChat::new().build());
    let mut mock = MockBot::new(input, handler);
    mock.dispatch().await;
    let responses = mock.get_responses();
    let captured = responses.sent_messages_photo.first().expect("sent a photo");
    assert_eq!(captured.bot_request.message_thread_id, Some(7));
    assert_eq!(captured.message.thread_id, Some(ThreadId(MessageId(7))));
    assert!(captured.message.is_topic_message);
}

#[tokio::test]
async fn document_keeps_the_requested_topic() {
    let handler = Update::filter_message().endpoint(|bot: Bot, msg: Message| async move {
        bot.send_document(InputFile::memory(b"sample".to_vec()).file_name("doc.txt"))
            .chat_id(msg.chat.id)
            .message_thread_id(ThreadId(MessageId(7)))
            .await?;
        Ok::<(), teloxide::RequestError>(())
    });
    let input = MockMessageText::new().chat(MockSupergroupChat::new().build());
    let mut mock = MockBot::new(input, handler);
    mock.dispatch().await;
    let responses = mock.get_responses();
    let captured = responses
        .sent_messages_document
        .first()
        .expect("sent a document");
    assert_eq!(captured.bot_request.message_thread_id, Some(7));
    assert_eq!(captured.message.thread_id, Some(ThreadId(MessageId(7))));
    assert!(captured.message.is_topic_message);
}

#[tokio::test]
async fn video_and_each_album_item_retain_sent_topic_with_no_implicit_topic_on_plain_send() {
    use teloxide::types::{InputMediaGroupItem, InputMediaPhoto};

    let thread_id = ThreadId(MessageId(17));
    let handler = Update::filter_message().endpoint(move |bot: Bot, msg: Message| async move {
        let media = || InputFile::memory(b"fixture".to_vec()).file_name("sample.png");
        let video = bot
            .send_video(InputFile::memory(b"fixture".to_vec()).file_name("sample.mp4"))
            .chat_id(msg.chat.id)
            .message_thread_id(thread_id)
            .await?;
        assert_eq!(video.thread_id, Some(thread_id));
        assert!(video.is_topic_message);

        let album = bot
            .send_media_group(
                msg.chat.id,
                [
                    InputMediaGroupItem::Photo(InputMediaPhoto::new(media())),
                    InputMediaGroupItem::Photo(InputMediaPhoto::new(media())),
                ],
            )
            .message_thread_id(thread_id)
            .await?;
        assert_eq!(album.len(), 2);
        for item in &album {
            assert_eq!(item.thread_id, Some(thread_id));
            assert!(item.is_topic_message);
        }

        let photo = bot.send_photo(media()).chat_id(msg.chat.id).await?;
        assert_eq!(photo.thread_id, None);
        assert!(!photo.is_topic_message);
        Ok::<(), teloxide::RequestError>(())
    });
    let input = MockMessageText::new().chat(MockSupergroupChat::new().build());
    let mut mock = MockBot::new(input, handler);
    mock.dispatch().await;
    let responses = mock.get_responses();
    assert_eq!(responses.sent_messages.len(), 4);
    assert_eq!(
        responses.sent_media_group[0].bot_request.message_thread_id,
        Some(17)
    );
}
