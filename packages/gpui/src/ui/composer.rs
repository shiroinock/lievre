//! コメントの入力欄、送信と破棄の操作、下書きの通知。
use std::time::Instant;

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyBinding, ParentElement, Render, SharedString, Styled, Subscription, Task,
    Window, actions, div, px,
};

use super::banner::{self, Banner};
use super::button::{Button, Tone, Variant};
use super::text::{Text, TextSize};
use super::textarea::{self, Textarea, TextareaEvent};
use crate::core::composer::{ComposerState, draft_deadline};
use crate::tokens::space;

const CONTEXT: &str = "LievreComposer";
actions!(lievre_composer, [Cancel, Submit, FocusNext, FocusPrevious]);

/// 起動時に一度呼び、操作ボタンと Textarea のキーを割り当てる。
pub fn init(cx: &mut App) {
    textarea::init(cx);
    let submit = if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    };
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new(submit, Submit, Some(CONTEXT)),
        KeyBinding::new("tab", FocusNext, Some(CONTEXT)),
        KeyBinding::new("shift-tab", FocusPrevious, Some(CONTEXT)),
    ]);
}

/// 入力欄を開くときの設定。
#[derive(Clone)]
pub struct ComposerOptions {
    /// 本文欄の読み上げに使う空でない名前。
    pub aria_label: SharedString,
    /// 本文が空のときに表示する文。
    pub placeholder: SharedString,
    /// 復元する下書き。
    pub initial_text: SharedString,
    /// 主ボタンの名前。
    pub submit_label: SharedString,
    /// 副ボタンの名前。
    pub cancel_label: SharedString,
}

impl Default for ComposerOptions {
    fn default() -> Self {
        Self {
            aria_label: "コメントの本文".into(),
            placeholder: "".into(),
            initial_text: "".into(),
            submit_label: "送る".into(),
            cancel_label: "やめる".into(),
        }
    }
}

/// コメント欄から呼び出し側への通知。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComposerEvent {
    /// 確定した本文を送る。完了か失敗を Composer に知らせる。
    Submit { text: String },
    /// 欄を閉じた。保存済みの下書きも消せる。
    Cancel,
    /// 間引いた下書きの通知。保存先は呼び出し側が決める。
    Changed { text: String },
    /// 破棄するかの確認欄を出した。
    DiscardRequested,
}

/// コメントの本文と操作をひとまとめにした入力欄。
pub struct Composer {
    input: Entity<Textarea>,
    submit_label: SharedString,
    cancel_label: SharedString,
    state: ComposerState,
    error: Option<SharedString>,
    first_edit: Option<Instant>,
    draft_timer: Option<Task<()>>,
    _events: Subscription,
}

impl EventEmitter<ComposerEvent> for Composer {}

impl Focusable for Composer {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Composer {
    /// 空の欄か、復元した下書きから開く。復元時は Changed を出さない。
    pub fn new(options: ComposerOptions, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            let mut area = Textarea::new(options.aria_label, cx)
                .placeholder(options.placeholder)
                .min_lines(2);
            area.set_text(options.initial_text, window, cx);
            area
        });
        let events = cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            TextareaEvent::Changed => this.edited(cx),
            TextareaEvent::Submit => this.submit(cx),
            TextareaEvent::Cancel => this.request_cancel(window, cx),
        });
        Self {
            input,
            submit_label: options.submit_label,
            cancel_label: options.cancel_label,
            state: ComposerState::Editing,
            error: None,
            first_edit: None,
            draft_timer: None,
            _events: events,
        }
    }

    /// 確定済みの本文。
    pub fn text<'a>(&self, cx: &'a App) -> &'a str {
        self.input.read(cx).text()
    }

    /// 入力欄の選択範囲などを調べるときに使う。
    pub fn textarea(&self) -> &Entity<Textarea> {
        &self.input
    }

    /// 送れる状態なら送信イベントを出し、結果を待つ間は入力と操作を止める。
    pub fn submit(&mut self, cx: &mut Context<Self>) {
        if self.input.read(cx).is_composing() {
            return;
        }
        let state = self.state.submit(self.text(cx));
        if state == self.state {
            return;
        }
        let text = self.text(cx).to_owned();
        self.state = state;
        self.error = None;
        self.first_edit = None;
        self.draft_timer = None;
        self.input
            .update(cx, |input, cx| input.set_disabled(true, cx));
        cx.emit(ComposerEvent::Submit { text });
        cx.notify();
    }

    /// 送信に成功したときに本文を空にして閉じる。
    pub fn finish_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.finish_submit() != self.state {
            self.close(window, cx);
        }
    }

    /// 失敗の理由を本文の上の Banner に表示する。
    pub fn set_error(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.error = Some(message.into());
        cx.notify();
    }

    /// 送信に失敗したとき、本文を保ち、本文欄にフォーカスを戻す。
    pub fn fail_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = self.state.fail_submit();
        if state == self.state {
            return;
        }
        self.state = state;
        self.error
            .get_or_insert_with(|| "もう一度送ってください。".into());
        self.input
            .update(cx, |input, cx| input.set_disabled(false, cx));
        self.focus_handle(cx).focus(window, cx);
        // 送信前に通知できなかった最後の編集と、失敗後の画面を保存済みの下書きに揃える。
        let text = self.text(cx).to_owned();
        cx.emit(ComposerEvent::Changed { text });
        cx.notify();
    }

    /// 保留中の下書きの通知をすぐ出す。Composer を捨てる前に呼ぶ。
    pub fn flush_draft(&mut self, cx: &mut Context<Self>) {
        if self.draft_timer.take().is_some() {
            self.first_edit = None;
            let text = self.text(cx).to_owned();
            cx.emit(ComposerEvent::Changed { text });
        }
    }

    /// キャンセルを要求する。本文があれば確認を出す。
    pub fn request_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).is_composing() {
            return;
        }
        let state = self.state.request_cancel(self.text(cx));
        if state == self.state {
            return;
        }
        match state {
            ComposerState::Closed => self.discard(window, cx),
            ComposerState::ConfirmingDiscard => {
                self.state = state;
                self.focus_handle(cx).focus(window, cx);
                cx.emit(ComposerEvent::DiscardRequested);
                cx.notify();
            }
            // hunk-review の新規コメント欄は同じ Esc の繰り返しで破棄する。
            // ここでは明示的な「破棄する」だけで捨て、2 回目の Esc は本文に戻す。
            ComposerState::Editing => self.keep_writing(window, cx),
            ComposerState::Submitting => {}
        }
    }

    fn discard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
        cx.emit(ComposerEvent::Cancel);
    }

    fn keep_writing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state = self.state.keep_writing();
        self.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state = ComposerState::Closed;
        self.error = None;
        self.first_edit = None;
        self.draft_timer = None;
        self.input
            .update(cx, |input, cx| input.set_text("", window, cx));
        cx.notify();
    }

    fn edited(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.state,
            ComposerState::Closed | ComposerState::Submitting
        ) {
            return;
        }
        self.state = self.state.edited();
        let executor = cx.background_executor();
        let now = executor.now();
        let first = *self.first_edit.get_or_insert(now);
        let timer = executor.timer(draft_deadline(first, now).saturating_duration_since(now));
        self.draft_timer = Some(cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |this, cx| {
                this.first_edit = None;
                let text = this.text(cx).to_owned();
                cx.emit(ComposerEvent::Changed { text });
            });
        }));
        cx.notify();
    }
}

impl Render for Composer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .id(("lievre-composer", cx.entity_id()))
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &Cancel, window, cx| this.request_cancel(window, cx)))
            .on_action(cx.listener(|this, _: &Submit, _, cx| this.submit(cx)))
            .on_action(cx.listener(|this, _: &FocusNext, window, cx| {
                if !this.input.read(cx).is_composing() {
                    window.focus_next(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &FocusPrevious, window, cx| {
                if !this.input.read(cx).is_composing() {
                    window.focus_prev(cx);
                }
            }));
        if self.state == ComposerState::Closed {
            return root;
        }
        let row = div().flex().items_center().w_full().gap(px(space::S2));
        let row = if self.state == ComposerState::ConfirmingDiscard {
            row.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(Text::new("破棄しますか？").size(TextSize::Small)),
            )
            .child(
                Button::new("keep-writing", "書き続ける")
                    .on_click(cx.listener(|this, _, window, cx| this.keep_writing(window, cx))),
            )
            .child(
                Button::new("discard", "破棄する")
                    .variant(Variant::Danger)
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.state.confirm_discard() != this.state
                            && !this.input.read(cx).is_composing()
                        {
                            this.discard(window, cx);
                        }
                    })),
            )
        } else {
            let sending = self.state == ComposerState::Submitting;
            let label = if sending {
                "送信中…".into()
            } else {
                self.submit_label.clone()
            };
            row.justify_end()
                .child(
                    Button::new("cancel", self.cancel_label.clone())
                        .disabled(sending)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.request_cancel(window, cx)),
                        ),
                )
                .child(
                    Button::new("submit", label)
                        .variant(Variant::Primary)
                        .disabled(!self.state.can_submit(self.text(cx)))
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                )
        };
        root.w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(space::S2))
            // エラーがない間も帯の高さと下の間隔を確保し、本文欄と操作の位置を保つ。
            .child(
                div()
                    .h(px(banner::HEIGHT))
                    .flex_none()
                    .children(self.error.as_ref().map(|error| {
                        Banner::new("composer-error", "送信できませんでした")
                            .tone(Tone::Danger)
                            .text(error.clone())
                    })),
            )
            .child(self.input.clone())
            .child(row)
    }
}
