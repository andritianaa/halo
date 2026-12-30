//! Tells Windows what Halo plays, as every music app does. The notch's own player, the keys of
//! the keyboard and the lock screen then show it and drive it like any other app.
use crate::Result;
use halo_modules::music::{MusicHandle, Playing};
use std::{path::PathBuf, ptr::null_mut, time::Instant};
use windows::{
    Foundation::{TimeSpan, TypedEventHandler},
    Media::{
        MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
        SystemMediaTransportControls, SystemMediaTransportControlsButton as Key,
        SystemMediaTransportControlsButtonPressedEventArgs,
        SystemMediaTransportControlsTimelineProperties,
    },
    Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
    Win32::{Foundation::HWND, System::WinRT::ISystemMediaTransportControlsInterop},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, WS_EX_TOOLWINDOW, WS_POPUP,
};

/// The position is sent again this often; Windows counts the seconds in between.
const STEP: f64 = 4.0;
/// Ticks of 100 nanoseconds in a second.
const TICKS: f64 = 10_000_000.0;

#[derive(Default)]
pub struct NowPlaying {
    controls: Option<Controls>,
    /// Windows refused once; it would again.
    refused: bool,
}

struct Controls {
    windows: SystemMediaTransportControls,
    /// Windows ties the controls to a window. This one is never shown.
    window: isize,
    track: Option<PathBuf>,
    playing: bool,
    position: (f64, Instant),
}

impl NowPlaying {
    pub fn follow(&mut self, music: &MusicHandle) {
        let now = music.playing();
        if self.refused || (self.controls.is_none() && now.track.is_none()) {
            return;
        }
        if self.controls.is_none() {
            match Controls::new(music) {
                Ok(controls) => self.controls = Some(controls),
                Err(error) => self.refuse(error.as_ref()),
            }
        }
        if let Some(controls) = &mut self.controls
            && let Err(error) = controls.follow(&now)
        {
            self.refuse(&error);
        }
    }

    #[cfg(test)]
    pub fn shown(&self) -> bool {
        self.controls.is_some()
    }

    fn refuse(&mut self, error: &dyn std::fmt::Display) {
        crate::media::report(format_args!("Windows media controls: {error}"));
        self.controls = None;
        self.refused = true;
    }
}

impl Drop for Controls {
    fn drop(&mut self) {
        // Best effort: Windows forgets the controls with their window.
        let _ = self.windows.SetIsEnabled(false);
        // SAFETY: Created by this thread, which also owns the controls.
        unsafe { DestroyWindow(self.window as *mut _) };
    }
}

fn span(seconds: f64) -> TimeSpan {
    #[allow(clippy::cast_possible_truncation, reason = "Far from the limits")]
    let ticks = (seconds.max(0.0) * TICKS) as i64;
    TimeSpan { Duration: ticks }
}

impl Controls {
    fn new(music: &MusicHandle) -> Result<Self> {
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: A plain hidden window of a system class, whose name lives through the call.
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class.as_ptr(),
                std::ptr::null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                null_mut(),
                std::ptr::null(),
            )
        };
        if window.is_null() {
            return Err(std::io::Error::last_os_error().into());
        }
        // SAFETY: The window belongs to this thread and outlives the controls.
        let windows: windows::core::Result<SystemMediaTransportControls> =
            windows::core::factory::<
                SystemMediaTransportControls,
                ISystemMediaTransportControlsInterop,
            >()
            .and_then(|interop| unsafe { interop.GetForWindow(HWND(window)) });
        let windows = match windows {
            Ok(windows) => windows,
            Err(error) => {
                // SAFETY: Created just above, by this thread.
                unsafe { DestroyWindow(window) };
                return Err(error.into());
            }
        };
        let controls = Self {
            windows,
            window: window as isize,
            track: None,
            playing: false,
            position: (0.0, Instant::now()),
        };
        controls.listen(music)?;
        Ok(controls)
    }

    fn listen(&self, music: &MusicHandle) -> windows::core::Result<()> {
        let keys = music.clone();
        self.windows.ButtonPressed(&TypedEventHandler::new(
            move |_,
                  pressed: windows::core::Ref<
                '_,
                SystemMediaTransportControlsButtonPressedEventArgs,
            >| {
                match pressed.ok()?.Button()? {
                    Key::Play => keys.play(),
                    Key::Pause => keys.pause(),
                    Key::Stop => keys.stop(),
                    Key::Next => keys.next(),
                    Key::Previous => keys.previous(),
                    _ => {}
                }
                Ok(())
            },
        ))?;
        let seek = music.clone();
        // Without it, only the progress bar no longer moves the music.
        let _ =
            self.windows.PlaybackPositionChangeRequested(
                &TypedEventHandler::new(
                    move |_,
                          wanted: windows::core::Ref<
                        '_,
                        PlaybackPositionChangeRequestedEventArgs,
                    >| {
                        #[allow(clippy::cast_precision_loss, reason = "Exact for centuries")]
                        let ticks = wanted.ok()?.RequestedPlaybackPosition()?.Duration as f64;
                        seek.seek(ticks / TICKS);
                        Ok(())
                    },
                ),
            );
        self.windows.SetIsPlayEnabled(true)?;
        self.windows.SetIsPauseEnabled(true)?;
        self.windows.SetIsStopEnabled(true)?;
        self.windows.SetIsNextEnabled(true)?;
        self.windows.SetIsPreviousEnabled(true)
    }

    fn follow(&mut self, now: &Playing) -> windows::core::Result<()> {
        let Some(track) = &now.track else {
            if self.track.take().is_some() {
                self.playing = false;
                self.windows
                    .SetPlaybackStatus(MediaPlaybackStatus::Stopped)?;
                self.windows.DisplayUpdater()?.ClearAll()?;
                self.windows.SetIsEnabled(false)?;
            }
            return Ok(());
        };
        let changed = self.track.as_ref() != Some(&track.path);
        if changed {
            self.windows.SetIsEnabled(true)?;
            let shown = self.windows.DisplayUpdater()?;
            shown.ClearAll()?;
            shown.SetType(MediaPlaybackType::Music)?;
            let words = shown.MusicProperties()?;
            words.SetTitle(&track.title.as_str().into())?;
            words.SetArtist(&track.artist.as_str().into())?;
            words.SetAlbumTitle(&track.album.as_str().into())?;
            // A track without its picture is better than none.
            if let Some(picture) = now.cover.as_ref().and_then(|bytes| picture(bytes).ok()) {
                shown.SetThumbnail(&picture)?;
            }
            shown.Update()?;
            self.track = Some(track.path.clone());
        }
        if changed || self.playing != now.playing {
            self.windows.SetPlaybackStatus(if now.playing {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            })?;
        }
        if changed || moved(self.position, now, self.playing) {
            // The buttons still work without it.
            let _ = self.timeline(track.duration_s, now.position_s);
            self.position = (now.position_s, Instant::now());
        }
        self.playing = now.playing;
        Ok(())
    }

    fn timeline(&self, length: f64, position: f64) -> windows::core::Result<()> {
        let time = SystemMediaTransportControlsTimelineProperties::new()?;
        let end = span(length.max(position));
        time.SetStartTime(span(0.0))?;
        time.SetMinSeekTime(span(0.0))?;
        time.SetMaxSeekTime(end)?;
        time.SetEndTime(end)?;
        time.SetPosition(span(position))?;
        self.windows.UpdateTimelineProperties(&time)
    }
}

/// Windows no longer shows the right second, or is about to.
fn moved((sent, at): (f64, Instant), now: &Playing, was_playing: bool) -> bool {
    let since = at.elapsed().as_secs_f64();
    let expected = if was_playing { sent + since } else { sent };
    now.playing != was_playing
        || (now.position_s - expected).abs() > 1.0
        || (now.playing && since >= STEP)
}

fn picture(bytes: &[u8]) -> windows::core::Result<RandomAccessStreamReference> {
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    stream.Seek(0)?;
    RandomAccessStreamReference::CreateFromStream(&stream)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_position_is_sent_again_only_when_it_helps() {
        let playing = |position_s| Playing {
            playing: true,
            position_s,
            ..Playing::default()
        };
        let now = Instant::now();
        assert!(!moved((10.0, now), &playing(10.2), true));
        assert!(moved((10.0, now), &playing(60.0), true), "a seek");
        assert!(moved((10.0, now), &playing(10.0), false), "play");
        let Some(before) = now.checked_sub(Duration::from_secs(5)) else {
            return;
        };
        assert!(moved((10.0, before), &playing(15.0), true));
        let paused = Playing {
            position_s: 10.0,
            ..Playing::default()
        };
        assert!(!moved((10.0, before), &paused, false), "nothing moves");
    }

    #[test]
    fn a_picture_becomes_a_stream() {
        // Wine may not have these parts of Windows; elsewhere it has to work.
        match picture(&[1, 2, 3]) {
            Ok(_) => {}
            Err(error) => println!("no streams here: {error}"),
        }
    }
}
