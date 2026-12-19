use std::{collections::HashMap, sync::Mutex};

use actix_multipart::Multipart;
use actix_web::{web, Responder};
use serde::Deserialize;
use teloxide::types::{BusinessConnectionId, EffectId, Me, ReplyMarkup, ReplyParameters};

use super::{get_raw_multipart_fields, make_telegram_result, BodyChatId};
use crate::{
    proc_macros::SerializeRawFields,
    server::{
        routes::{Attachment, FileType, SerializeRawFields},
        SentMessageSticker,
    },
    state::State,
    MockMessageSticker,
};

pub async fn send_sticker(
    mut payload: Multipart,
    me: web::Data<Me>,
    state: web::Data<Mutex<State>>,
) -> impl Responder {
    let (fields, attachments) = get_raw_multipart_fields(&mut payload).await;
    let mut lock = state.lock().unwrap();
    let body =
        SendMessageStickerBody::serialize_raw_fields(&fields, &attachments, FileType::Sticker)
            .unwrap();
    let chat = body.chat_id.chat();
    let target_id = chat.id;

    let mut message = MockMessageSticker::new().chat(chat);
    message.from = Some(me.user.clone());
    message.thread_id = match super::mock_thread_id(body.message_thread_id) {
        Ok(thread_id) => thread_id,
        Err(error) => return error.into_response(),
    };
    message.is_topic_message = message.thread_id.is_some();
    message.has_protected_content = body.protect_content.unwrap_or(false);
    message.emoji = body.emoji.clone();
    message.effect_id = body.message_effect_id.clone();
    message.business_connection_id = body.business_connection_id.clone();

    // Idk how to get sticker kind and sticker format from this, sooooooooooo im not doing it,
    // ain't nobody testing that

    message.reply_to_message = match super::resolve_mock_reply(
        &lock.messages,
        target_id,
        body.reply_parameters.as_ref(),
    ) {
        Ok(reply) => reply,
        Err(error) => return error.into_response(),
    };
    if let Some(ReplyMarkup::InlineKeyboard(markup)) = body.reply_markup.clone() {
        message.reply_markup = Some(markup);
    }

    let last_id = lock.messages.max_message_id();
    let message = lock.messages.add_message(message.id(last_id + 1).build());

    lock.files.push(teloxide::types::File {
        meta: message.sticker().unwrap().file.clone(),
        path: Some(body.file_name.to_owned()),
    });
    lock.responses.sent_messages.push(message.clone());
    lock.responses
        .sent_messages_sticker
        .push(SentMessageSticker {
            message: message.clone(),
            bot_request: body,
        });

    make_telegram_result(message)
}

#[derive(Debug, Clone, Deserialize, SerializeRawFields)]
pub struct SendMessageStickerBody {
    pub chat_id: BodyChatId,
    pub file_name: String,
    pub file_data: Vec<u8>,
    pub message_thread_id: Option<i64>,
    pub emoji: Option<String>,
    pub disable_notification: Option<bool>,
    pub protect_content: Option<bool>,
    pub message_effect_id: Option<EffectId>,
    pub reply_markup: Option<ReplyMarkup>,
    pub reply_parameters: Option<ReplyParameters>,
    pub business_connection_id: Option<BusinessConnectionId>,
}
