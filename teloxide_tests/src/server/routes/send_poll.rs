use std::sync::Mutex;

use actix_web::{error::ErrorBadRequest, web, HttpResponse};
use chrono::DateTime;
use serde::Deserialize;
use teloxide::types::{
    BusinessConnectionId, EffectId, InputPollOption, Me, MessageEntity, ParseMode, PollOption,
    PollType, ReplyMarkup, ReplyParameters, Seconds,
};

use super::{make_telegram_result, BodyChatId};
use crate::{
    server::{routes::check_if_message_exists, SentMessagePoll},
    state::State,
    MockMessagePoll,
};

#[derive(Debug, Deserialize, Clone)]
pub struct SendMessagePollBody {
    pub chat_id: BodyChatId,
    pub message_thread_id: Option<i64>,
    pub question: String,
    pub question_parse_mode: Option<ParseMode>,
    pub question_entities: Option<Vec<MessageEntity>>,
    pub options: Vec<InputPollOption>,
    pub is_anonymous: Option<bool>,
    pub r#type: Option<PollType>,
    pub allows_multiple_answers: Option<bool>,
    pub correct_option_ids: Option<Vec<u8>>,
    pub explanation: Option<String>,
    pub explanation_parse_mode: Option<ParseMode>,
    pub explanation_entities: Option<Vec<MessageEntity>>,
    pub open_period: Option<Seconds>,
    pub close_date: Option<i64>,
    pub is_closed: Option<bool>,
    pub disable_notification: Option<bool>,
    pub protect_content: Option<bool>,
    pub message_effect_id: Option<EffectId>,
    pub reply_markup: Option<ReplyMarkup>,
    pub reply_parameters: Option<ReplyParameters>,
    pub business_connection_id: Option<BusinessConnectionId>,
}

pub async fn send_poll(
    state: web::Data<Mutex<State>>,
    body: web::Json<SendMessagePollBody>,
    me: web::Data<Me>,
) -> HttpResponse {
    let mut lock = state.lock().unwrap();
    let chat = body.chat_id.chat();
    let target_id = chat.id;
    let mut message = // Creates the message, which will be mutated to fit the needed shape
        MockMessagePoll::new().chat(chat);
    message.from = Some(me.user.clone());
    message.has_protected_content = body.protect_content.unwrap_or(false);
    message.business_connection_id = body.business_connection_id.clone();

    message.question = body.question.clone();
    let mut options = vec![];
    for (index, option) in body.options.iter().enumerate() {
        options.push(PollOption {
            text: option.text.clone(),
            text_entities: match &option.formatting {
                Some(teloxide::types::InputPollOptionFormatting::TextEntities(entities)) => {
                    Some(entities.clone())
                }
                _ => None,
            },
            voter_count: 0,
            persistent_id: format!("option-{index}"),
            media: None,
            added_by_user: None,
            added_by_chat: None,
            addition_date: None,
        });
    }
    message.options = options;
    message.is_anonymous = body.is_anonymous.unwrap_or(true);
    message.poll_type = body.r#type.clone().unwrap_or(PollType::Regular);
    message.allows_multiple_answers = body.allows_multiple_answers.unwrap_or(false);
    message.correct_option_ids = body.correct_option_ids.clone();
    message.explanation = body.explanation.clone();
    message.explanation_entities = body.explanation_entities.clone();
    message.open_period = body.open_period;
    message.close_date = body
        .close_date
        .and_then(|timestamp| DateTime::from_timestamp(timestamp, 0));
    message.effect_id = body.message_effect_id.clone();
    message.question_entities = body.question_entities.clone();

    if let Some(reply_parameters) = &body.reply_parameters {
        let reply_chat_id = super::reply_chat_id(reply_parameters, target_id);
        let Some(reply_message_id) = reply_parameters.message_id else {
            return ErrorBadRequest("The mock does not implement replies to ephemeral messages")
                .into();
        };
        check_if_message_exists!(lock, reply_chat_id, reply_message_id.0);
        let reply_to_message = lock
            .messages
            .get_message(reply_chat_id, reply_message_id.0)
            .unwrap();
        message.reply_to_message = Some(Box::new(reply_to_message.clone()));
    }
    if let Some(ReplyMarkup::InlineKeyboard(markup)) = body.reply_markup.clone() {
        message.reply_markup = Some(markup);
    }

    let last_id = lock.messages.max_message_id();
    let message = lock.messages.add_message(message.id(last_id + 1).build());

    lock.responses.sent_messages.push(message.clone());
    lock.responses.sent_messages_poll.push(SentMessagePoll {
        message: message.clone(),
        bot_request: body.into_inner(),
    });

    make_telegram_result(message)
}

pub async fn send_poll_multipart(
    payload: actix_multipart::Multipart,
    state: web::Data<Mutex<State>>,
    me: web::Data<Me>,
) -> HttpResponse {
    match super::parse_text_form(
        payload,
        &[
            "question",
            "question_parse_mode",
            "type",
            "explanation",
            "explanation_parse_mode",
            "business_connection_id",
            "message_effect_id",
            "description",
            "description_parse_mode",
        ],
        &["media", "explanation_media"],
    )
    .await
    {
        Ok(body) => send_poll(state, web::Json(body), me).await,
        Err(response) => response,
    }
}
