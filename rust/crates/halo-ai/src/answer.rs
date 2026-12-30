//! Reads what a provider answers, and says plainly what went wrong.
use crate::Provider;
use serde_json::Value;

/// The longest answer kept: far more than any note.
const MOST: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NoKey,
    NoModel,
    WrongKey,
    /// The key is good, but not for this.
    NotAllowed,
    NoCredit,
    TooMany,
    WrongModel,
    TooLong,
    /// The provider refused the request itself.
    Refused,
    Down,
    Offline,
    Slow,
    /// The answer stopped before its end.
    Cut,
    Empty,
    /// The address is not one, or nothing there talks like an AI service.
    Address,
    /// The address sends elsewhere; the key was not sent on.
    Moved,
    /// Plain HTTP outside this PC and the local network.
    NotSecure,
    Other(u16),
}

impl Problem {
    /// The end of its text's key in the locale files.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::NoKey => "no_key",
            Self::NoModel => "no_model",
            Self::WrongKey => "wrong_key",
            Self::NotAllowed => "not_allowed",
            Self::NoCredit => "no_credit",
            Self::TooMany => "too_many",
            Self::WrongModel => "wrong_model",
            Self::TooLong => "too_long",
            Self::Refused => "refused",
            Self::Down => "down",
            Self::Offline => "offline",
            Self::Slow => "slow",
            Self::Cut => "cut",
            Self::Empty => "empty",
            Self::Address => "address",
            Self::Moved => "moved",
            Self::NotSecure => "not_secure",
            Self::Other(_) => "other",
        }
    }
}

/// What an HTTP error means. Providers disagree on the number, so the text is read too: it is
/// compared, never shown or logged, since some repeat a part of the key in it.
#[must_use]
pub fn problem(status: u16, body: &str) -> Problem {
    let body = body.to_ascii_lowercase();
    let says = |words: &[&str]| words.iter().any(|word| body.contains(word));
    match status {
        300..=399 => Problem::Moved,
        402 => Problem::NoCredit,
        400 | 403 | 429
            if says(&[
                "insufficient_quota",
                "credit balance",
                "insufficient balance",
                "insufficient credit",
                "exceeded your current quota, please check your plan and billing",
            ]) =>
        {
            Problem::NoCredit
        }
        401 => Problem::WrongKey,
        400 | 403
            if says(&[
                "api_key_invalid",
                "api key not valid",
                "invalid api key",
                "incorrect api key",
                "invalid_api_key",
            ]) =>
        {
            Problem::WrongKey
        }
        403 => Problem::NotAllowed,
        404 => Problem::WrongModel,
        408 | 504 => Problem::Slow,
        413 => Problem::TooLong,
        400 | 422
            if says(&[
                "context_length",
                "context length",
                "too long",
                "maximum context",
            ]) =>
        {
            Problem::TooLong
        }
        400 | 422 if says(&["model_not_found", "model not found", "invalid model"]) => {
            Problem::WrongModel
        }
        400 | 422 => Problem::Refused,
        429 => Problem::TooMany,
        500.. => Problem::Down,
        _ => Problem::Other(status),
    }
}

/// A streamed answer, read as it comes.
pub struct Answer {
    provider: Provider,
    line: Vec<u8>,
    data: String,
    read: usize,
    text: bool,
    ended: bool,
    cut: bool,
}

impl Answer {
    #[must_use]
    pub fn new(provider: Provider) -> Self {
        Self {
            provider,
            line: Vec::new(),
            data: String::new(),
            read: 0,
            text: false,
            ended: false,
            cut: false,
        }
    }

    /// The text these bytes add.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<String, Problem> {
        self.read += bytes.len();
        if self.read > MOST {
            return Err(Problem::TooLong);
        }
        let mut text = String::new();
        for &byte in bytes {
            if byte == b'\n' {
                let line = std::mem::take(&mut self.line);
                self.take_line(&line, &mut text)?;
            } else {
                self.line.push(byte);
            }
        }
        self.text |= !text.is_empty();
        Ok(text)
    }

    /// Call at the end of the stream: the last text, and whether the model stopped at its limit
    /// before it had finished.
    pub fn finish(mut self) -> Result<(String, bool), Problem> {
        let rest = self.feed(b"\n\n")?;
        if !self.ended {
            return Err(if self.text {
                Problem::Cut
            } else {
                Problem::Empty
            });
        }
        if !self.text {
            return Err(Problem::Empty);
        }
        Ok((rest, self.cut))
    }

    fn take_line(&mut self, line: &[u8], text: &mut String) -> Result<(), Problem> {
        let line = String::from_utf8_lossy(line);
        let line = line.trim_end_matches('\r');
        if let Some(data) = line.strip_prefix("data:") {
            if !self.data.is_empty() {
                self.data.push('\n');
            }
            self.data.push_str(data.trim_start());
        } else if line.is_empty() && !self.data.is_empty() {
            let data = std::mem::take(&mut self.data);
            if data.trim() == "[DONE]" {
                self.ended = true;
            } else if let Ok(event) = serde_json::from_str(&data) {
                self.event(&event, text)?;
            }
        }
        Ok(())
    }

    fn event(&mut self, event: &Value, text: &mut String) -> Result<(), Problem> {
        if let Some(error) = event.get("error").filter(|error| !error.is_null()) {
            let status = error.get("code").and_then(Value::as_u64);
            let known = match error.get("type").and_then(Value::as_str) {
                Some("overloaded_error" | "api_error") => 503,
                Some("rate_limit_error") => 429,
                Some("authentication_error") => 401,
                _ => 400,
            };
            let status = status.and_then(|code| u16::try_from(code).ok());
            return Err(problem(status.unwrap_or(known), &error.to_string()));
        }
        let stop = match self.provider {
            Provider::Claude => {
                match event["type"].as_str() {
                    Some("message_stop") => self.ended = true,
                    Some("content_block_delta") if event["delta"]["type"] == "text_delta" => {
                        text.push_str(event["delta"]["text"].as_str().unwrap_or_default());
                    }
                    _ => {}
                }
                &event["delta"]["stop_reason"]
            }
            Provider::Gemini => {
                let first = &event["candidates"][0];
                for part in first["content"]["parts"].as_array().into_iter().flatten() {
                    if part["thought"] != true {
                        text.push_str(part["text"].as_str().unwrap_or_default());
                    }
                }
                &first["finishReason"]
            }
            _ => {
                let first = &event["choices"][0];
                content(&first["delta"]["content"], text);
                &first["finish_reason"]
            }
        };
        if let Some(stop) = stop.as_str().filter(|stop| !stop.is_empty()) {
            self.ended = true;
            self.cut |= matches!(stop, "length" | "max_tokens" | "MAX_TOKENS");
        }
        Ok(())
    }
}

/// Text, or a list of pieces as Mistral sends them; what the model thinks is left out.
fn content(value: &Value, text: &mut String) {
    if let Some(value) = value.as_str() {
        text.push_str(value);
    }
    for part in value.as_array().into_iter().flatten() {
        if part["type"] == "text" {
            text.push_str(part["text"].as_str().unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(provider: Provider, stream: &str, step: usize) -> Result<(String, bool), Problem> {
        let mut answer = Answer::new(provider);
        let mut text = String::new();
        for bytes in stream.as_bytes().chunks(step) {
            text += &answer.feed(bytes)?;
        }
        let (rest, cut) = answer.finish()?;
        Ok((text + &rest, cut))
    }

    #[test]
    fn answers_are_read_in_pieces_of_any_size() {
        let openai = "data: {\"choices\":[{\"delta\":{\"content\":\"Dé\"}}]}\r\n\r\n: ping\n\n\
            data: {\"choices\":[{\"delta\":{\"content\":[{\"type\":\"thinking\"},{\"type\":\"text\",\"text\":\"jà\"}]},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n";
        let claude = "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"x\"}}\n\n\
            data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Déjà\"}}\n\n\
            data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"max_tokens\"}}\n\ndata: {\"type\":\"message_stop\"}\n\n";
        let gemini = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"x\",\"thought\":true},{\"text\":\"Déjà\"}]},\"finishReason\":\"MAX_TOKENS\"}]}";
        for step in [1, 7, 10_000] {
            for (provider, stream) in [
                (Provider::Mistral, openai),
                (Provider::Claude, claude),
                (Provider::Gemini, gemini),
            ] {
                assert_eq!(read(provider, stream, step), Ok(("Déjà".into(), true)));
            }
        }
    }

    #[test]
    fn a_broken_answer_is_never_taken_for_a_whole_one() {
        let piece = "data: {\"choices\":[{\"delta\":{\"content\":\"half\"}}]}\n\n";
        assert_eq!(read(Provider::OpenAi, piece, 9), Err(Problem::Cut));
        assert_eq!(read(Provider::OpenAi, "", 1), Err(Problem::Empty));
        assert_eq!(
            read(Provider::OpenAi, "data: [DONE]\n\n", 5),
            Err(Problem::Empty)
        );
        let error = "data: {\"error\":{\"code\":402,\"message\":\"no\"}}\n\n";
        assert_eq!(read(Provider::OpenRouter, error, 9), Err(Problem::NoCredit));
    }

    #[test]
    fn errors_say_what_to_do() {
        for (status, body, problem_) in [
            (401, "", Problem::WrongKey),
            (400, "{\"reason\":\"API_KEY_INVALID\"}", Problem::WrongKey),
            (429, "insufficient_quota", Problem::NoCredit),
            (400, "Your credit balance is too low", Problem::NoCredit),
            (429, "slow down", Problem::TooMany),
            (307, "", Problem::Moved),
            (503, "", Problem::Down),
        ] {
            assert_eq!(problem(status, body), problem_);
        }
    }
}
