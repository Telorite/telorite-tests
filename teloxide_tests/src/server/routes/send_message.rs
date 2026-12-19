use std::sync::Mutex;

use actix_web::{web, Responder};
use serde::Deserialize;
use teloxide::types::{
    BusinessConnectionId, EffectId, LinkPreviewOptions, Me, MessageEntity, ParseMode, ReplyMarkup,
    ReplyParameters,
};

use super::{make_telegram_result, BodyChatId};
use crate::{dataset::message_common::MockMessageText, server::SentMessageText, state::State};

#[derive(Debug, Deserialize, Clone)]
pub struct SendMessageTextBody {
    pub chat_id: BodyChatId,
    pub text: String,
    pub message_thread_id: Option<i64>,
    pub parse_mode: Option<ParseMode>,
    pub entities: Option<Vec<MessageEntity>>,
    pub link_preview_options: Option<LinkPreviewOptions>,
    pub disable_notification: Option<bool>,
    pub protect_content: Option<bool>,
    pub message_effect_id: Option<EffectId>,
    pub reply_markup: Option<ReplyMarkup>,
    pub reply_parameters: Option<ReplyParameters>,
    pub business_connection_id: Option<BusinessConnectionId>,
}

pub async fn send_message(
    body: web::Json<SendMessageTextBody>,
    me: web::Data<Me>,
    state: web::Data<Mutex<State>>,
) -> impl Responder {
    let mut lock = state.lock().unwrap();
    let chat = body.chat_id.chat();
    let target_id = chat.id;
    let mut message = // Creates the message, which will be mutated to fit the needed shape
        MockMessageText::new().text(&body.text).chat(chat);
    message.from = Some(me.user.clone());
    message.has_protected_content = body.protect_content.unwrap_or(false);
    message.effect_id = body.message_effect_id.clone();
    message.business_connection_id = body.business_connection_id.clone();

    message.thread_id = match super::mock_thread_id(body.message_thread_id) {
        Ok(thread_id) => thread_id,
        Err(error) => return error.into_response(),
    };
    message.is_topic_message = message.thread_id.is_some();

    message.entities = body.entities.clone().unwrap_or_default();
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

    lock.responses.sent_messages.push(message.clone());
    lock.responses.sent_messages_text.push(SentMessageText {
        message: message.clone(),
        bot_request: body.into_inner(),
    });

    make_telegram_result(message)
}
