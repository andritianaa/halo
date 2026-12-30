use super::{Action, Editor, Result, SettingsView, TEXT, Ui, icon, round_to_i32_ties_even};

#[derive(Default)]
struct Notice {
    elapsed: f64,
    start: f64,
    phase: Phase,
}

#[derive(Default, PartialEq)]
enum Phase {
    #[default]
    Settled,
    Showing,
    Hiding,
}

impl Notice {
    pub fn show(&mut self) {
        self.phase = Phase::Showing;
        self.elapsed = 0.0;
    }

    pub fn dismiss(&mut self) {
        self.start = self.opacity();
        self.phase = Phase::Hiding;
        self.elapsed = 0.0;
    }

    pub fn moving(&self) -> bool {
        self.phase != Phase::Settled
    }

    pub fn leaving(&self) -> bool {
        self.phase == Phase::Hiding
    }

    fn duration(&self) -> f64 {
        if self.leaving() { 0.250 } else { 0.350 }
    }

    fn opacity(&self) -> f64 {
        // Both transforms use the same exponential ease as the original banner.
        match self.phase {
            Phase::Showing => {
                let remaining = (1.0 - self.elapsed / self.duration()).clamp(0.0, 1.0);
                1.0 - (6.0 * remaining).exp_m1() / 6.0_f64.exp_m1()
            }
            Phase::Hiding => {
                let t = (self.elapsed / self.duration()).min(1.0);
                self.start * (1.0 - (5.0 * t).exp_m1() / 5.0_f64.exp_m1())
            }
            Phase::Settled => 1.0,
        }
    }

    pub(super) fn offset(&self) -> f64 {
        20.0 * (1.0 - self.opacity())
    }

    fn advance(&mut self, seconds: f64) -> bool {
        self.elapsed += seconds.max(0.0);
        self.elapsed >= self.duration()
    }
}

// The restart prompt floats above the scrolling content.
#[derive(Default)]
pub struct Prompt {
    requested: bool,
    animation: Notice,
}

impl Prompt {
    pub(super) fn sync(&mut self, show: bool) {
        if self.requested == show {
            return;
        }
        self.requested = show;
        if show {
            self.animation.show();
        } else {
            self.animation.dismiss();
        }
    }

    pub fn visible(&self) -> bool {
        self.requested || self.moving()
    }

    pub fn moving(&self) -> bool {
        self.animation.moving()
    }

    pub fn advance(&mut self, seconds: f64) {
        if self.moving() && self.animation.advance(seconds) {
            self.animation.phase = Phase::Settled;
        }
    }

    pub(super) fn offset(&self) -> f64 {
        self.animation.offset()
    }
}

impl SettingsView {
    pub(super) fn draw_prompts(&mut self, editor: &Editor) -> Result<()> {
        let (accent, strong) = self.current_accent(editor);
        let shift = self.layout.shift();
        let first = self.hits.len();
        self.feedback.shift = shift;
        let mut ui = Ui {
            feedback: &mut self.feedback,
            canvas: crate::dialogs::canvas(&mut self.image, &mut self.font, self.scale),
            icons: &self.icons,
            update_icons: &self.update_icons,
            editor,
            locale: &self.locale,
            tool: None,
            hits: &mut self.hits,
            accent,
            strong,
            control_right: self.layout.wide(805.2),
            layout: self.layout,
            card_fill: [8; 3],
            top: 0.0,
            card_height: self.card_height,
            turn: None,
            caret_visible: self.caret_visible,
            main_thumb_state: super::dropdown::ThumbState::Idle,
        };
        ui.canvas.target.origin.0 += shift;
        let mut bottom = self.layout.content_end() - 4.0;
        if self.restart.visible() {
            bottom -= ui.restart_prompt(&self.restart)?;
        }
        if self.announcement.visible() {
            ui.announcement_prompt(&self.announcement, bottom)?;
        }
        self.feedback.shift = 0.0;
        for (rect, _) in &mut self.hits[first..] {
            rect[0] += shift;
        }
        Ok(())
    }
}

impl Ui<'_> {
    pub(super) fn discussion_icon(&mut self, center: f64) {
        // The Updates glyph is normalized to 36 units, without the original
        // XAML path's (2,3)..(23,24) inset in a 24-unit Canvas.
        let unit = 32.0 / 24.0;
        icon::paint(
            &mut self.canvas.target,
            &self.update_icons.discussion,
            (244.25 + 2.0 * unit, center - 16.0 + 3.0 * unit),
            (21.0 * unit, 36.0, [10, 132, 255], icon::FillRule::EvenOdd),
        );
    }

    fn summary_lines(&mut self, summary: &str, width: f64, bottom: f64) -> Result<Vec<String>> {
        let message = if summary.trim().is_empty() {
            "Pinned announcement on GitHub Discussions."
        } else {
            summary
        };
        let mut lines = self.wrap_lines(message, width, 11.5)?;
        // Leave both actions reachable even with an unusually long cached summary.
        let max_lines = ((bottom - 90.0 - 44.61) / 13.723).floor().max(1.0);
        let max_lines = usize::try_from(round_to_i32_ties_even(max_lines))?;
        if lines.len() > max_lines {
            lines.truncate(max_lines);
            if let Some(last) = lines.last_mut() {
                last.push('…');
            }
        }
        Ok(lines)
    }

    fn announcement_title(
        &mut self,
        title: &str,
        (index, count): (usize, usize),
        (title_y, width): (f64, f64),
    ) -> Result<()> {
        let mut title_width = width;
        if count > 1 {
            let badge = format!("{}/{}", index + 1, count);
            let scale = self.canvas.target.scale;
            let w = self.canvas.font.label(&badge, 10.5)?.advance / scale + 12.0;
            title_width -= 8.0 + w;
            let text = self.canvas.font.label(title, 13.5)?.advance / scale;
            let left = 290.25 + title_width.min(text) + 8.0;
            self.canvas
                .fill([left, title_y - 7.25, w, 14.5], 6.0, [15, 39, 67]);
            self.canvas
                .label(&badge, (left + w / 2.0, title_y), (10.5, [100, 181, 255]))?;
        }
        self.canvas
            .left(title, (290.25, title_y, title_width), (13.5, TEXT))?;
        Ok(())
    }

    fn announcement_actions(
        &mut self,
        prompt: &Prompt,
        center: f64,
        (x, dismiss, details): (f64, f64, f64),
    ) -> Result<()> {
        let first = self.hits.len();
        self.draw_button(
            [x, center - 17.0, dismiss, 34.0],
            "settings.announcement.dismiss",
            Action::Announcement(false),
            false,
        )?;
        self.draw_button(
            [self.wide(827.75) - details, center - 17.0, details, 34.0],
            "settings.announcement.details",
            Action::Announcement(true),
            true,
        )?;
        if !prompt.requested {
            self.hits.truncate(first);
        }
        Ok(())
    }

    fn announcement_prompt(&mut self, prompt: &Prompt, bottom: f64) -> Result<()> {
        let items = &self.editor.notices.announcements;
        // During the exit animation keep rendering the last dismissed item.
        let index = self
            .editor
            .notices
            .announcement_index
            .min(items.len().saturating_sub(1));
        let Some(item) = items.get(index) else {
            return Ok(());
        };
        let dismiss = self.button_width("settings.announcement.dismiss", 68.0, 18.0)?;
        let details = self.button_width("settings.announcement.details", 110.0, 18.0)?;
        let x = self.wide(827.75) - details - 8.0 - dismiss;
        let width = x - 14.0 - 290.25;
        let lines = self.summary_lines(&item.summary, width, bottom)?;
        let text_height = 18.11 + 13.723 * f64::from(u32::try_from(lines.len())?);
        let height = 26.5 + text_height.max(34.0);
        let y = bottom - height + prompt.offset();
        let center = y + height / 2.0;
        let opacity = prompt.animation.opacity();
        self.prompt_shadow(y, height, opacity);
        self.canvas
            .fill([225.0, y, self.wide(620.0), height], 16.0, [13, 84, 157]);
        self.canvas.fill(
            [226.25, y + 1.25, self.wide(617.5), height - 2.5],
            14.75,
            [16, 22, 32],
        );
        self.discussion_icon(center);
        let title_y = center - text_height / 2.0 + 8.05;
        self.announcement_title(&item.title, (index, items.len()), (title_y, width))?;
        self.draw_lines(&lines, (290.25, title_y + 16.92), 11.5, 13.723)?;
        self.hits.push((
            [225.0, y, self.wide(620.0), height],
            Action::PromptBackground,
        ));
        self.announcement_actions(prompt, center, (x, dismiss, details))?;
        Ok(())
    }

    fn restart_background(&mut self, prompt: &Prompt, (y, height): (f64, f64), center: f64) {
        let rect = [225.0, y, self.wide(620.0), height];
        self.hits.push((rect, Action::PromptBackground));
        self.prompt_shadow(y, height, prompt.animation.opacity());
        self.canvas.fill(rect, 16.0, [154, 98, 12]);
        self.canvas.fill(
            [226.25, y + 1.25, self.wide(617.5), height - 2.5],
            14.75,
            [24, 20, 14],
        );
        icon::paint(
            &mut self.canvas.target,
            &self.update_icons.restart,
            (244.25, center - 16.0),
            (32.0, 24.0, [255, 159, 10], icon::FillRule::EvenOdd),
        );
    }

    fn restart_actions(
        &mut self,
        prompt: &Prompt,
        center: f64,
        (actions_x, later, now): (f64, f64, f64),
    ) -> Result<()> {
        let first = self.hits.len();
        self.draw_button(
            [actions_x, center - 17.0, later, 34.0],
            "settings.restartBanner.later",
            Action::RestartLater,
            false,
        )?;
        self.draw_button(
            [self.wide(827.75) - now, center - 17.0, now, 34.0],
            "settings.restartBanner.restartNow",
            Action::RestartNow,
            true,
        )?;
        if !prompt.requested {
            self.hits.truncate(first);
        }
        Ok(())
    }

    fn restart_prompt(&mut self, prompt: &Prompt) -> Result<f64> {
        let later = self.button_width("settings.restartBanner.later", 68.0, 18.0)?;
        let now = self.button_width("settings.restartBanner.restartNow", 110.0, 18.0)?;
        let actions_x = self.wide(827.75) - now - 8.0 - later;
        let width = actions_x - 14.0 - 290.25;
        let lines = self.wrap_lines(
            &self.locale.get("settings.restartBanner.message"),
            width,
            11.5,
        )?;
        let text_height = 18.11 + 13.723 * f64::from(u32::try_from(lines.len())?);
        let height = 26.5 + text_height.max(34.0);
        let y = self.layout.content_end() + 4.0 - height + prompt.offset();
        let center = y + height / 2.0;
        self.restart_background(prompt, (y, height), center);
        let text_top = center - text_height / 2.0;
        self.text(
            "settings.restartBanner.title",
            290.25,
            text_top + 8.05,
            width,
            13.5,
            TEXT,
        )?;
        self.draw_lines(&lines, (290.25, text_top + 24.97), 11.5, 13.723)?;
        self.restart_actions(prompt, center, (actions_x, later, now))?;
        Ok(height)
    }

    fn prompt_shadow(&mut self, y: f64, height: f64, opacity: f64) {
        if self.editor.data.enable_shadow {
            for spread in (1..=20).rev().map(f64::from) {
                self.canvas.target.opacity = opacity * 0.045 * (1.0 - spread / 21.0);
                self.canvas.fill(
                    [
                        225.0 - spread,
                        y + 4.0 - spread,
                        self.wide(620.0) + spread * 2.0,
                        height + spread * 2.0,
                    ],
                    16.0 + spread,
                    [0; 3],
                );
            }
        }
        self.canvas.target.opacity = opacity;
    }
}
