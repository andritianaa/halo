//! What the closed notch shows while nothing plays: three places, from left to right.
use super::NotchSettings;

/// One thing a place can show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RestItem {
    /// The place stays empty.
    #[default]
    None,
    /// The local time.
    Time,
    /// The local date.
    Date,
    /// The last weather reading.
    Weather,
    /// Processor load.
    Cpu,
    /// Memory in use.
    Memory,
    /// Battery of the PC, or of the device chosen for the battery indicator.
    Battery,
    /// Download rate.
    Network,
    /// The first open task of the day.
    NextTask,
    /// How many tasks are open.
    Tasks,
    /// Time left in the focus session.
    Focus,
    /// The next reminder to come.
    Reminder,
    /// Sound volume.
    Volume,
    /// Bluetooth headset and its battery.
    Headset,
    /// Use of the AI subscription.
    AiUsage,
}

impl RestItem {
    /// Every choice with its name in the settings file, in the order of the menu.
    pub const ALL: [(Self, &'static str); 15] = [
        (Self::None, "none"),
        (Self::Time, "time"),
        (Self::Date, "date"),
        (Self::Weather, "weather"),
        (Self::Cpu, "cpu"),
        (Self::Memory, "memory"),
        (Self::Battery, "battery"),
        (Self::Network, "network"),
        (Self::NextTask, "nextTask"),
        (Self::Tasks, "tasks"),
        (Self::Focus, "focus"),
        (Self::Reminder, "reminder"),
        (Self::Volume, "volume"),
        (Self::Headset, "headset"),
        (Self::AiUsage, "aiUsage"),
    ];

    /// The name in the settings file.
    #[must_use]
    pub fn id(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(item, _)| *item == self)
            .map_or("none", |(_, id)| id)
    }

    /// An unknown name leaves the place empty.
    fn named(name: &str) -> Self {
        Self::ALL
            .iter()
            .find(|(_, id)| id.eq_ignore_ascii_case(name.trim()))
            .map_or(Self::None, |(item, _)| *item)
    }
}

impl NotchSettings {
    /// Whether the places were chosen one by one. Until then they follow `idle_widget`, the
    /// single choice of 1.0.1.
    #[must_use]
    pub fn rest_chosen(&self) -> bool {
        [&self.idle_left, &self.idle_center, &self.idle_right]
            .iter()
            .any(|name| !name.is_empty())
    }

    /// The places, from left to right.
    #[must_use]
    pub fn rest_items(&self) -> [RestItem; 3] {
        if self.rest_chosen() {
            return [&self.idle_left, &self.idle_center, &self.idle_right]
                .map(|name| RestItem::named(name));
        }
        let (left, right) = match self.idle_widget.as_str() {
            "time" => (RestItem::Time, RestItem::None),
            "weather" => (RestItem::None, RestItem::Weather),
            "both" => (RestItem::Time, RestItem::Weather),
            _ => (RestItem::None, RestItem::None),
        };
        [left, RestItem::None, right]
    }

    /// Changes one place, 0 being the left one, and keeps what the others show.
    pub fn set_rest_item(&mut self, place: usize, item: RestItem) {
        let mut items = self.rest_items();
        if let Some(slot) = items.get_mut(place) {
            *slot = item;
        }
        [self.idle_left, self.idle_center, self.idle_right] =
            items.map(|item| item.id().to_owned());
    }

    /// Whether any place of the closed notch is in use.
    #[must_use]
    pub fn rests(&self) -> bool {
        self.rest_items() != [RestItem::None; 3]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_the_last_version_shows_the_same_things() {
        use RestItem::{None, Time, Weather};
        for (old, items) in [
            ("none", [None, None, None]),
            ("time", [Time, None, None]),
            ("weather", [None, None, Weather]),
            ("both", [Time, None, Weather]),
            ("strange", [None, None, None]),
        ] {
            let json = format!("{{\"IdleWidget\":\"{old}\"}}");
            let settings = NotchSettings::from_plain_json_str(&json).unwrap();
            assert_eq!(settings.rest_items(), items, "{old}");
            assert!(!settings.rest_chosen());
        }
    }

    #[test]
    fn changing_one_place_keeps_the_others_and_survives_a_reload() {
        let mut settings = NotchSettings {
            idle_widget: "both".into(),
            ..NotchSettings::default()
        };
        let before = settings.clone();
        settings.set_rest_item(1, RestItem::AiUsage);
        assert!(!settings.value_equals(&before));
        let json = serde_json::to_string(&settings).unwrap();
        let mut settings = NotchSettings::from_plain_json_str(&json).unwrap();
        let chosen = [RestItem::Time, RestItem::AiUsage, RestItem::Weather];
        assert_eq!(settings.rest_items(), chosen);
        for place in 0..3 {
            settings.set_rest_item(place, RestItem::None);
        }
        assert!(!settings.rests(), "the old choice does not come back");
        settings.idle_left = "teapot".into();
        assert!(!settings.rests());
        for (item, id) in RestItem::ALL {
            assert_eq!((RestItem::named(id), item.id()), (item, id));
        }
    }
}
