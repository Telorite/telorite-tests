use std::sync::Mutex;

use actix_web::{error::ErrorBadRequest, web, HttpResponse, ResponseError};
use serde::Deserialize;
use teloxide::{
    types::{BusinessConnectionId, LinkPreviewOptions, MessageEntity, ParseMode, ReplyMarkup},
    ApiError,
};

use super::{BodyChatId, BotApiError};
use crate::{
    server::{routes::make_telegram_result, EditedMessageText},
    state::State,
};

#[derive(Debug, Deserialize, Clone)]
pub struct EditMessageTextBody {
    pub chat_id: Option<BodyChatId>,
    pub message_id: Option<i32>,
    pub inline_message_id: Option<String>,
    pub text: String,
    pub parse_mode: Option<ParseMode>,
    pub entities: Option<Vec<MessageEntity>>,
    pub link_preview_options: Option<LinkPreviewOptions>,
    pub reply_markup: Option<ReplyMarkup>,
    pub business_connection_id: Option<BusinessConnectionId>,
}

pub async fn edit_message_text(
    body: web::Json<EditMessageTextBody>,
    state: web::Data<Mutex<State>>,
) -> HttpResponse {
    match (
        body.chat_id.clone(),
        body.message_id,
        body.inline_message_id.clone(),
    ) {
        (Some(chat_id), Some(message_id), None) => {
            let mut lock = state.lock().unwrap();
            let Some(old_message) = lock.messages.get_message(chat_id.chat().id, message_id) else {
                return BotApiError::new(ApiError::MessageToEditNotFound).error_response();
            };

            let old_reply_markup = old_message
                .reply_markup()
                .map(|kb| ReplyMarkup::InlineKeyboard(kb.clone()));
            let entities = body.entities.as_deref().unwrap_or_default();
            if old_message.text() == Some(&body.text)
                && old_reply_markup == body.reply_markup
                && old_message.entities().unwrap_or_default() == entities
            {
                return BotApiError::new(ApiError::MessageNotModified).error_response();
            }

            lock.messages.edit_message_field(
                chat_id.chat().id,
                message_id,
                "text",
                body.text.clone(),
            );
            lock.messages
                .edit_message_field(chat_id.chat().id, message_id, "entities", entities);
            let message = lock
                .messages
                .edit_message_reply_markup(chat_id.chat().id, message_id, body.reply_markup.clone())
                .unwrap();

            lock.responses.edited_messages_text.push(EditedMessageText {
                message: message.clone(),
                bot_request: body.into_inner(),
            });

            make_telegram_result(message)
        }
        // No implementation for inline messages yet, so just return success
        (None, None, Some(_)) => make_telegram_result(true),
        _ => ErrorBadRequest("No message_id or inline_message_id were provided").into(),
    }
}

pub async fn edit_message_text_multipart(
    payload: actix_multipart::Multipart,
    state: web::Data<Mutex<State>>,
) -> HttpResponse {
    match super::parse_text_form(
        payload,
        &[
            "text",
            "parse_mode",
            "inline_message_id",
            "business_connection_id",
        ],
        &["rich_message"],
    )
    .await
    {
        Ok(body) => edit_message_text(web::Json(body), state).await,
        Err(error) => error.into_response(),
    }
}
