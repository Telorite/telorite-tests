use std::{collections::HashMap, str::from_utf8};

use actix_web::{error::ResponseError, http::header::ContentType, HttpResponse};
use futures_util::{stream::StreamExt as _, TryStreamExt};
use serde::{Deserialize, Serialize};
use serde_json::json;
use teloxide::{
    types::{Chat, MessageEntity, ParseMode, Seconds},
    ApiError,
};

use crate::dataset::{MockPrivateChat, MockSupergroupChat};

pub mod answer_callback_query;
pub mod ban_chat_member;
pub mod copy_message;
pub mod delete_message;
pub mod delete_messages;
pub mod download_file;
pub mod edit_message_caption;
pub mod edit_message_reply_markup;
pub mod edit_message_text;
pub mod forward_message;
pub mod get_file;
pub mod get_me;
pub mod get_updates;
pub mod get_webhook_info;
pub mod pin_chat_message;
pub mod restrict_chat_member;
pub mod send_animation;
pub mod send_audio;
pub mod send_chat_action;
pub mod send_contact;
pub mod send_dice;
pub mod send_document;
pub mod send_invoice;
pub mod send_location;
pub mod send_media_group;
pub mod send_message;
pub mod send_photo;
pub mod send_poll;
pub mod send_sticker;
pub mod send_venue;
pub mod send_video;
pub mod send_video_note;
pub mod send_voice;
pub mod set_message_reaction;
pub mod set_my_commands;
pub mod unban_chat_member;
pub mod unpin_all_chat_messages;
pub mod unpin_chat_message;

/// Telegram accepts both `i64` and `String` for chat_id,
/// so it is a wrapper for both
#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum BodyChatId {
    Text(String),
    Id(i64),
}

impl BodyChatId {
    /// Returns the ID of the chat
    pub fn id(&self) -> i64 {
        match self {
            BodyChatId::Text(_) => 123456789,
            BodyChatId::Id(id) => *id,
        }
    }

    /// Returns the chat
    pub fn chat(&self) -> Chat {
        let chat_id: i64 = self.id();
        if chat_id < 0 {
            MockSupergroupChat::new().id(chat_id).build()
        } else {
            MockPrivateChat::new().id(chat_id).build()
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(untagged)]
pub enum MediaGroupInputMedia {
    InputMediaAudio(MediaGroupInputMediaAudio),
    InputMediaDocument(MediaGroupInputMediaDocument),
    InputMediaPhoto(MediaGroupInputMediaPhoto),
    InputMediaVideo(MediaGroupInputMediaVideo),
}

#[derive(Debug, Deserialize, Clone)]
pub struct MediaGroupInputMediaAudio {
    pub r#type: String,
    pub file_name: String,
    pub file_data: Vec<u8>,
    pub caption: Option<String>,
    pub parse_mode: Option<ParseMode>,
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub duration: Option<Seconds>,
    pub performer: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MediaGroupInputMediaDocument {
    pub r#type: String,
    pub file_name: String,
    pub file_data: Vec<u8>,
    pub caption: Option<String>,
    pub parse_mode: Option<ParseMode>,
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub disable_content_type_detection: Option<bool>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MediaGroupInputMediaPhoto {
    pub r#type: String,
    pub file_name: String,
    pub file_data: Vec<u8>,
    pub caption: Option<String>,
    pub parse_mode: Option<ParseMode>,
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub show_caption_above_media: Option<bool>,
    pub has_spoiler: Option<bool>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct MediaGroupInputMediaVideo {
    pub r#type: String,
    pub file_name: String,
    pub file_data: Vec<u8>,
    pub caption: Option<String>,
    pub parse_mode: Option<ParseMode>,
    pub caption_entities: Option<Vec<MessageEntity>>,
    pub show_caption_above_media: Option<bool>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<Seconds>,
    pub supports_streaming: Option<bool>,
    pub has_spoiler: Option<bool>,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum FileType {
    Photo,
    Video,
    Audio,
    Document,
    Sticker,
    Voice,
    VideoNote,
    Animation,
}

impl FileType {
    pub fn field_and_fallback_filename(&self) -> (&'static str, &'static str) {
        match self {
            Self::Photo => ("photo", "no_name.jpg"),
            Self::Video => ("video", "no_name.mp4"),
            Self::Audio => ("audio", "no_name.mp3"),
            Self::Document => ("document", "no_name.txt"),
            Self::Sticker => ("sticker", "no_name.png"),
            Self::Voice => ("voice", "no_name.mp3"),
            Self::VideoNote => ("video_note", "no_name.mp4"),
            Self::Animation => ("animation", "no_name.gif"),
        }
    }
}

pub struct Attachment {
    pub file_name: String,
    pub file_data: Vec<u8>,
}

pub trait SerializeRawFields {
    fn serialize_raw_fields(
        fields: &HashMap<String, String>,
        attachments: &HashMap<String, Attachment>,
        file_type: FileType,
    ) -> Option<Self>
    where
        Self: Sized;
}

#[derive(Debug, Serialize)]
struct TelegramResponse {
    ok: bool,
    error_code: u16,
    description: String,
}

#[derive(Debug, PartialEq, Hash, Eq, Clone)]
struct BotApiError {
    error: ApiError,
}

impl BotApiError {
    pub fn new(error: ApiError) -> Self {
        Self { error }
    }
}

impl std::fmt::Display for BotApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.error.fmt(f)
    }
}

impl ResponseError for BotApiError {
    fn status_code(&self) -> actix_web::http::StatusCode {
        actix_web::http::StatusCode::BAD_REQUEST
    }

    fn error_response(&self) -> HttpResponse<actix_web::body::BoxBody> {
        let response = TelegramResponse {
            ok: false,
            error_code: self.status_code().as_u16(),
            description: self.error.to_string(),
        };
        HttpResponse::build(self.status_code())
            .insert_header(ContentType::json())
            .body(serde_json::to_string(&response).unwrap())
    }
}

// TODO: replace usages with appropriate error values from teloxide::ApiError.
macro_rules! check_if_message_exists {
    ($lock:expr, $chat_id:expr, $msg_id:expr) => {
        if $lock.messages.get_message($chat_id, $msg_id).is_none() {
            return super::bot_api_bad_request("Bad Request: Message not found");
        }
    };
}

pub(crate) use check_if_message_exists;

pub async fn get_raw_multipart_fields(
    payload: &mut actix_multipart::Multipart,
) -> (HashMap<String, String>, HashMap<String, Attachment>) {
    let mut fields = HashMap::new();
    let mut attachments = HashMap::new();
    while let Ok(Some(mut field)) = payload.try_next().await {
        let disposition = field.content_disposition().unwrap();
        let name = disposition.get_name().unwrap().to_owned();
        let file_name = disposition.get_filename().map(str::to_owned);
        let mut data = Vec::new();
        while let Some(chunk) = field.next().await {
            data.extend_from_slice(&chunk.unwrap());
        }
        if let Some(file_name) = file_name {
            attachments.insert(
                name,
                Attachment {
                    file_name,
                    file_data: data,
                },
            );
        } else {
            fields.insert(name, from_utf8(&data).unwrap().to_owned());
        }
    }
    (fields, attachments)
}

pub fn make_telegram_result<T>(result: T) -> HttpResponse
where
    T: Serialize,
{
    HttpResponse::Ok().body(
        json!({
            "ok": true,
            "result": result,
        })
        .to_string(),
    )
}

pub(crate) struct MockBadRequest(&'static str);

impl MockBadRequest {
    fn into_response(self) -> HttpResponse {
        bot_api_bad_request(self.0)
    }
}

fn mock_thread_id(raw: Option<i64>) -> Result<Option<teloxide::types::ThreadId>, MockBadRequest> {
    use teloxide::types::{MessageId, ThreadId};
    raw.map(|id| {
        i32::try_from(id)
            .map(|id| ThreadId(MessageId(id)))
            .map_err(|_| MockBadRequest("Bad Request: message_thread_id is out of range"))
    })
    .transpose()
}

fn resolve_mock_reply(
    messages: &crate::server::messages::Messages,
    destination: teloxide::types::ChatId,
    parameters: Option<&teloxide::types::ReplyParameters>,
) -> Result<Option<Box<teloxide::types::Message>>, MockBadRequest> {
    use teloxide::types::Recipient;
    let Some(parameters) = parameters else {
        return Ok(None);
    };
    let Some(message_id) = parameters.message_id else {
        return Err(MockBadRequest(
            "Bad Request: The mock does not implement replies to ephemeral messages",
        ));
    };
    let chat_id = reply_chat_id(parameters, destination);
    // This mock does not resolve channel aliases to actual chats, so only
    // consider a missing reply optional when it explicitly refers to the same chat.
    let same_chat = parameters
        .chat_id
        .as_ref()
        .is_none_or(|target| matches!(target, Recipient::Id(id) if *id == destination));
    match messages.get_message(chat_id, message_id.0) {
        Some(message) => Ok(Some(Box::new(message))),
        None if same_chat && parameters.allow_sending_without_reply == Some(true) => Ok(None),
        None => Err(MockBadRequest("Bad Request: Message not found")),
    }
}

fn reply_chat_id(
    parameters: &teloxide::types::ReplyParameters,
    destination: teloxide::types::ChatId,
) -> teloxide::types::ChatId {
    use teloxide::types::{ChatId, Recipient};
    match &parameters.chat_id {
        Some(Recipient::Id(id)) => *id,
        Some(Recipient::ChannelUsername(name)) => ChatId(BodyChatId::Text(name.clone()).id()),
        None => destination,
    }
}

fn bot_api_bad_request(description: &str) -> HttpResponse {
    HttpResponse::BadRequest().json(TelegramResponse {
        ok: false,
        error_code: 400,
        description: description.to_owned(),
    })
}

pub(crate) async fn parse_text_form<T: serde::de::DeserializeOwned>(
    mut payload: actix_multipart::Multipart,
    string_fields: &[&str],
    unsupported_fields: &[&str],
) -> Result<T, MockBadRequest> {
    let (fields, attachments) = get_raw_multipart_fields(&mut payload).await;
    if !attachments.is_empty()
        || unsupported_fields
            .iter()
            .any(|key| fields.contains_key(*key))
    {
        return Err(MockBadRequest(
            "Bad Request: mocked route does not implement these media fields",
        ));
    }
    let body = fields
        .into_iter()
        .map(|(key, value)| {
            let wire_value = if string_fields.contains(&key.as_str())
                || key == "chat_id" && value.starts_with('@')
            {
                serde_json::Value::String(value)
            } else {
                serde_json::from_str(&value)
                    .map_err(|_| MockBadRequest("Bad Request: invalid multipart field"))?
            };
            Ok((key, wire_value))
        })
        .collect::<Result<serde_json::Map<String, serde_json::Value>, MockBadRequest>>()?;
    serde_json::from_value(serde_json::Value::Object(body))
        .map_err(|_| MockBadRequest("Bad Request: invalid multipart body"))
}
