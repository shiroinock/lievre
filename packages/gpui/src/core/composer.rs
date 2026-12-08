//! コメントを送る欄の状態と、下書きの通知時刻。
use std::time::{Duration, Instant};

/// Composer の表示と操作を決める状態。本文は入力欄が持つ。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ComposerState {
    #[default]
    Editing,
    ConfirmingDiscard,
    Submitting,
    Closed,
}

impl ComposerState {
    pub fn is_empty(text: &str) -> bool {
        text.trim().is_empty()
    }

    pub fn can_submit(self, text: &str) -> bool {
        self == Self::Editing && !Self::is_empty(text)
    }

    pub fn edited(self) -> Self {
        self.keep_writing()
    }

    pub fn request_cancel(self, text: &str) -> Self {
        match self {
            Self::Editing if Self::is_empty(text) => Self::Closed,
            Self::Editing => Self::ConfirmingDiscard,
            Self::ConfirmingDiscard => Self::Editing,
            _ => self,
        }
    }

    pub fn confirm_discard(self) -> Self {
        match self {
            Self::ConfirmingDiscard => Self::Closed,
            _ => self,
        }
    }

    pub fn keep_writing(self) -> Self {
        match self {
            Self::ConfirmingDiscard => Self::Editing,
            _ => self,
        }
    }

    pub fn submit(self, text: &str) -> Self {
        if self.can_submit(text) {
            Self::Submitting
        } else {
            self
        }
    }

    pub fn finish_submit(self) -> Self {
        match self {
            Self::Submitting => Self::Closed,
            _ => self,
        }
    }

    pub fn fail_submit(self) -> Self {
        match self {
            Self::Submitting => Self::Editing,
            _ => self,
        }
    }
}

/// 最後の編集から 300 ms、通知前の最初の編集から最大 2 秒で通知する。
pub fn draft_deadline(first_edit: Instant, last_edit: Instant) -> Instant {
    const QUIET: Duration = Duration::from_millis(300);
    const MAX_WAIT: Duration = Duration::from_secs(2);
    (last_edit + QUIET).min(first_edit + MAX_WAIT)
}

#[cfg(test)]
mod tests {
    use super::{ComposerState::*, *};

    #[test]
    fn blank_text_can_close_without_confirmation_but_cannot_submit() {
        for text in ["", " \n\t　"] {
            assert!(ComposerState::is_empty(text));
            assert_eq!(Editing.submit(text), Editing);
            assert_eq!(Editing.request_cancel(text), Closed);
        }
    }

    #[test]
    fn confirmation_requires_explicit_discard_and_editing_dismisses_it() {
        let text = "parseDate の試験を足しました。";
        let awaiting = Editing.request_cancel(text);
        assert_eq!(awaiting, ConfirmingDiscard);
        assert_eq!(awaiting.submit(text), awaiting);
        assert_eq!(awaiting.confirm_discard(), Closed);
        assert_eq!(awaiting.request_cancel(text), Editing);
        assert_eq!(awaiting.keep_writing(), Editing);
        assert_eq!(awaiting.edited(), Editing);
    }

    #[test]
    fn submit_can_finish_or_return_to_editing_and_retry() {
        let text = "parseDate の試験を足しました。";
        let sending = Editing.submit(text);
        assert_eq!(sending, Submitting);
        assert!(!sending.can_submit(text));
        assert_eq!(sending.request_cancel(text), sending);
        assert_eq!(sending.edited(), sending);
        let retry = sending.fail_submit();
        assert_eq!(retry, Editing);
        assert!(retry.can_submit(text));
        assert_eq!(retry.submit(text).finish_submit(), Closed);
        assert_eq!(Closed.submit(text), Closed);
        assert_eq!(Editing.finish_submit(), Editing);
    }

    #[test]
    fn draft_deadline_waits_for_quiet_and_caps_continuous_editing() {
        let first = Instant::now();
        let after = |ms| first + Duration::from_millis(ms);
        assert_eq!(draft_deadline(first, first), after(300));
        assert_eq!(draft_deadline(first, after(250)), after(550));
        assert_eq!(draft_deadline(first, after(1750)), after(2000));
        assert_eq!(draft_deadline(after(2001), after(2001)), after(2301));
    }
}
